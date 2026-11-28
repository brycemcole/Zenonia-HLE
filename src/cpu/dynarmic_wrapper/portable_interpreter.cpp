#include "portable_interpreter.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdlib>
#include <cstdio>
#include <cstring>
#include <limits>
#include <numeric>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <vector>

#include "dynarmic/frontend/A32/FPSCR.h"
#include "dynarmic/frontend/A32/PSR.h"
#include "dynarmic/frontend/A32/a32_location_descriptor.h"
#include "dynarmic/frontend/A32/a32_types.h"
#include "dynarmic/frontend/A32/translate/a32_translate.h"
#include "dynarmic/ir/basic_block.h"
#include "dynarmic/ir/cond.h"
#include "dynarmic/ir/microinstruction.h"
#include "dynarmic/ir/opcodes.h"
#include "dynarmic/ir/opt/passes.h"
#include "dynarmic/ir/terminal.h"
#include "dynarmic/ir/type.h"

namespace touchHLE::cpu {

namespace A32 = Dynarmic::A32;
namespace IR = Dynarmic::IR;
namespace Opt = Dynarmic::Optimization;
using u128 = unsigned __int128;

static const bool g_stall_profile =
    std::getenv("TOUCHHLE_STALL_PROFILE") != nullptr;
static std::uint64_t g_stall_translate_blocks = 0;
static std::uint64_t g_stall_translate_ns = 0;

namespace {

template <typename To, typename From> To bit_copy(const From &from) {
  static_assert(sizeof(To) == sizeof(From));
  To to;
  std::memcpy(&to, &from, sizeof(to));
  return to;
}

std::uint32_t nz_flags(std::uint64_t value, unsigned bits) {
  const std::uint64_t mask = bits == 32 ? 0xffffffffULL : ~0ULL;
  value &= mask;
  return (value == 0 ? 0x40000000U : 0U) |
         ((value >> (bits - 1)) ? 0x80000000U : 0U);
}

__attribute__((always_inline)) inline bool
condition_passed(IR::Cond cond, std::uint32_t cpsr) {
  const bool n = cpsr & 0x80000000U;
  const bool z = cpsr & 0x40000000U;
  const bool c = cpsr & 0x20000000U;
  const bool v = cpsr & 0x10000000U;
  switch (cond) {
  case IR::Cond::EQ: return z;
  case IR::Cond::NE: return !z;
  case IR::Cond::CS: return c;
  case IR::Cond::CC: return !c;
  case IR::Cond::MI: return n;
  case IR::Cond::PL: return !n;
  case IR::Cond::VS: return v;
  case IR::Cond::VC: return !v;
  case IR::Cond::HI: return c && !z;
  case IR::Cond::LS: return !c || z;
  case IR::Cond::GE: return n == v;
  case IR::Cond::LT: return n != v;
  case IR::Cond::GT: return !z && n == v;
  case IR::Cond::LE: return z || n != v;
  case IR::Cond::AL: return true;
  case IR::Cond::NV: return false;
  }
  return false;
}

double rounded(double value, std::uint8_t mode) {
  switch (mode) {
  case 0: return std::nearbyint(value);
  case 1: return std::ceil(value);
  case 2: return std::floor(value);
  case 3: return std::trunc(value);
  case 4: return std::round(value);
  default: return std::trunc(value);
  }
}

} // namespace

struct PortableInterpreter::Impl {
  struct Result {
    u128 value = 0;
    std::uint32_t nzcv = 0;
    bool carry = false;
    bool overflow = false;
    bool has_nzcv = false;
  };

  struct PreparedInstruction {
    IR::Opcode opcode = IR::Opcode::NUM_OPCODE;
    unsigned name = 0;
    std::array<IR::Value, IR::max_arg_count> args{};
    std::array<u128, IR::max_arg_count> payloads{};
    std::uint8_t immediate_mask = 0;
    std::uint8_t result_mask = 0;
    std::uint8_t nzcv_mask = 0;
    std::uint8_t a32_register_mask = 0;
    std::uint8_t a32_ext_register_mask = 0;
  };

  struct CachedBlock {
    using NativeEntry = bool (Impl::*)(CachedBlock &);
    enum class DirectTerminal {
      None,
      Link,
      Dispatch,
      If,
    };
    struct SimpleTerminal {
      DirectTerminal kind = DirectTerminal::None;
      IR::LocationDescriptor target{0};
    };
    // CheckHalt is transparent here: the run loop already returns on a
    // pending halt before applying any terminal.
    static SimpleTerminal classify_simple(const IR::Terminal &term) {
      if (const auto *link = boost::get<IR::Term::LinkBlock>(&term))
        return {DirectTerminal::Link, link->next};
      if (const auto *link = boost::get<IR::Term::LinkBlockFast>(&term))
        return {DirectTerminal::Link, link->next};
      if (boost::get<IR::Term::ReturnToDispatch>(&term) ||
          boost::get<IR::Term::PopRSBHint>(&term) ||
          boost::get<IR::Term::FastDispatchHint>(&term))
        return {DirectTerminal::Dispatch, IR::LocationDescriptor{0}};
      if (const auto *check = boost::get<IR::Term::CheckHalt>(&term))
        return classify_simple(check->else_);
      return {};
    }

    std::unique_ptr<IR::Block> ir;
    std::vector<Result> values;
    std::vector<PreparedInstruction> instructions;
    // Zero means the generic interpreter owns this instruction. Other values
    // identify the first instruction of a compiler-built fused native span.
    std::vector<std::uint8_t> native_spans;
    std::size_t native_instruction_count = 0;
    NativeEntry native_entry = nullptr;
    NativeEntry aot_fn = nullptr;
    bool hook_pc = false;
    std::uint64_t execution_count = 0;
    IR::Cond condition;
    IR::LocationDescriptor condition_failed_location;
    std::size_t condition_failed_cycles;
    std::size_t cycles;
    IR::LocationDescriptor end_location;
    IR::Terminal terminal;
    DirectTerminal direct_terminal = DirectTerminal::None;
    IR::LocationDescriptor direct_target{0};
    CachedBlock *direct_target_block = nullptr;
    IR::Cond if_cond = IR::Cond::AL;
    SimpleTerminal if_then;
    SimpleTerminal if_else;
    CachedBlock *if_then_block = nullptr;
    CachedBlock *if_else_block = nullptr;

    explicit CachedBlock(std::unique_ptr<IR::Block> block)
        : ir(std::move(block)),
          values(ir->size() + 1),
          condition(ir->GetCondition()),
          condition_failed_location(
              ir->HasConditionFailedLocation()
                  ? ir->ConditionFailedLocation()
                  : ir->EndLocation()),
          condition_failed_cycles(
              std::max<std::size_t>(1, ir->ConditionFailedCycleCount())),
          cycles(std::max<std::size_t>(1, ir->CycleCount())),
          end_location(ir->EndLocation()),
          terminal(ir->GetTerminal()) {
      instructions.reserve(ir->size());
      const SimpleTerminal simple = classify_simple(terminal);
      if (simple.kind != DirectTerminal::None) {
        direct_terminal = simple.kind;
        direct_target = simple.target;
      } else if (const auto *branch = boost::get<IR::Term::If>(&terminal)) {
        const SimpleTerminal then_term = classify_simple(branch->then_);
        const SimpleTerminal else_term = classify_simple(branch->else_);
        if (then_term.kind != DirectTerminal::None &&
            else_term.kind != DirectTerminal::None) {
          direct_terminal = DirectTerminal::If;
          if_cond = branch->if_;
          if_then = then_term;
          if_else = else_term;
        }
      }
    }
  };

    static constexpr std::uint8_t kNativeArithmeticStore = 2;
    static constexpr std::uint8_t kNativeRegArithmeticStore = 3;
    static constexpr std::uint8_t kNativeNzcvStore = 0x82;
    static constexpr std::uint8_t kNativeArithmeticMemoryLoadStore = 4;
    static constexpr std::uint8_t kNativeRegArithmeticMemoryLoadStore = 5;
    static constexpr std::uint8_t kNativeMemoryLoadStore = 6;
    static constexpr std::uint8_t kNativeArithmeticMemoryLoadExtendStore = 7;
    static constexpr std::uint8_t kNativeRegArithmeticMemoryLoadExtendStore = 8;
    static constexpr std::uint8_t kNativeMemoryLoadExtendStore = 9;
    static constexpr std::uint8_t kNativeArithmeticMemoryLoadExtend = 10;
    static constexpr std::uint8_t kNativeRegArithmeticMemoryLoadExtend = 11;
    static constexpr std::uint8_t kNativeMemoryLoadExtend = 12;

  struct BlockL1Entry {
    std::uint64_t key = 0;
    CachedBlock *block = nullptr;
  };

  PortableInterpreterHost &host;
  const Dynarmic::HaltReason &pending_halt;
  std::array<std::uint32_t, 16> regs{};
  std::array<std::uint32_t, 64> extregs{};
  std::uint32_t cpsr = 0;
  std::uint32_t fpscr = 0;
  bool check_bit = false;
  std::uint8_t *direct_memory = nullptr;
  std::uint64_t direct_memory_null_segment_size = 0;
  std::size_t block_cap = 0;
  std::unordered_map<std::uint64_t, std::unique_ptr<CachedBlock>> cache;
  static constexpr std::size_t kBlockL1Size = 1U << 14;
  std::array<BlockL1Entry, kBlockL1Size> block_l1{};
  bool block_l1_enabled = false;
  bool cache_profile_enabled = false;
  std::uint64_t cache_l1_hits = 0;
  std::uint64_t cache_map_hits = 0;
  std::uint64_t cache_misses = 0;
  std::uint64_t cache_translate_ns = 0;
  std::uint64_t cache_translate_max_ns = 0;
  std::uint64_t cache_rehashes = 0;
  std::uint64_t direct_link_hits = 0;
  std::uint64_t direct_link_resolves = 0;
  std::uint64_t native_blocks = 0;
  std::uint64_t native_spans_built = 0;
  std::uint64_t native_span_hits = 0;
  std::uint64_t native_instructions = 0;
  bool native_reg_arithmetic_enabled = true;
  bool native_arithmetic_store_enabled = true;
  bool native_nzcv_store_enabled = true;
  bool native_memory_load_store_enabled = true;
  bool native_arithmetic_memory_load_enabled = true;
  std::size_t cache_bucket_count = 0;
  bool aot_profile_enabled = false;
  const bool legacy_nzcv_operands =
      std::getenv("TOUCHHLE_LEGACY_NZCV_OPERANDS") != nullptr;
  std::uint64_t profiled_blocks = 0;
  std::uint64_t next_profile_report = 1U << 26;
  std::unordered_map<std::uint64_t, std::uint64_t> block_counts;
  bool sampled_profile_enabled = false;
  bool sampled_profile_active = false;
  bool sampled_profile_reported = false;
  unsigned sampled_profile_shift = 10;
  std::uint64_t sampled_profile_mask = (1U << 10) - 1;
  std::uint64_t sampled_profile_target = 1U << 14;
  std::string sampled_profile_trigger_file;
  std::uint64_t sampled_profile_trigger_poll_blocks = 0;
  std::uint64_t sampled_profile_blocks = 0;
  std::uint64_t sampled_profile_samples = 0;
  bool perf_report_enabled = false;
  std::uint64_t perf_blocks = 0;
  std::uint64_t perf_ir_instructions = 0;
  std::uint64_t perf_guest_cycles = 0;
  std::chrono::steady_clock::time_point perf_report_start;
  bool opcode_profile_enabled = false;
  bool opcode_profile_reported = false;
  std::uint64_t opcode_profile_blocks = 0;
  std::uint64_t opcode_profile_samples = 0;
  std::vector<std::uint64_t> opcode_counts;
  enum class ZenoniaFontFastPathState {
    Unchecked,
    Enabled,
    Disabled,
  };
  ZenoniaFontFastPathState zenonia_font_fast_path =
      ZenoniaFontFastPathState::Unchecked;
  std::uint64_t zenonia_font_fast_path_calls = 0;
  std::uint64_t zenonia_font_fast_path_pixels = 0;
  ZenoniaFontFastPathState zenonia_font_command_fast_path =
      ZenoniaFontFastPathState::Unchecked;
  std::uint64_t zenonia_font_command_fast_path_calls = 0;
  std::uint64_t zenonia_font_command_fast_path_pixels = 0;
  ZenoniaFontFastPathState zenonia_font_min_blend_fast_path =
      ZenoniaFontFastPathState::Unchecked;
  std::uint64_t zenonia_font_min_blend_fast_path_calls = 0;
  std::uint64_t zenonia_font_min_blend_fast_path_pixels = 0;
  ZenoniaFontFastPathState zenonia_font_scaled_add_fast_path =
      ZenoniaFontFastPathState::Unchecked;
  std::uint64_t zenonia_font_scaled_add_fast_path_calls = 0;
  std::uint64_t zenonia_font_scaled_add_fast_path_pixels = 0;
  ZenoniaFontFastPathState zenonia_font_alpha_add_fast_path =
      ZenoniaFontFastPathState::Unchecked;
  std::uint64_t zenonia_font_alpha_add_fast_path_calls = 0;
  std::uint64_t zenonia_font_alpha_add_fast_path_pixels = 0;
  ZenoniaFontFastPathState zenonia_font_matrix_blend_fast_path =
      ZenoniaFontFastPathState::Unchecked;
  std::uint64_t zenonia_font_matrix_blend_fast_path_calls = 0;
  std::uint64_t zenonia_font_matrix_blend_fast_path_pixels = 0;
  ZenoniaFontFastPathState zenonia_font_average_blend_fast_path =
      ZenoniaFontFastPathState::Unchecked;
  std::uint64_t zenonia_font_average_blend_fast_path_calls = 0;
  std::uint64_t zenonia_font_average_blend_fast_path_pixels = 0;
  ZenoniaFontFastPathState zenonia_font_clipped_average_blend_fast_path =
      ZenoniaFontFastPathState::Unchecked;
  std::uint64_t zenonia_font_clipped_average_blend_fast_path_calls = 0;
  std::uint64_t zenonia_font_clipped_average_blend_fast_path_pixels = 0;
  ZenoniaFontFastPathState zenonia_font_rle_scan_fast_path =
      ZenoniaFontFastPathState::Unchecked;
  std::uint64_t zenonia_font_rle_scan_fast_path_calls = 0;
  std::uint64_t zenonia_font_rle_scan_fast_path_tokens = 0;
  ZenoniaFontFastPathState zenonia_rgb565_eighth_blend_fast_path =
      ZenoniaFontFastPathState::Unchecked;
  std::uint64_t zenonia_rgb565_eighth_blend_fast_path_calls = 0;
  std::uint64_t zenonia_rgb565_eighth_blend_fast_path_pixels = 0;
  ZenoniaFontFastPathState
      zenonia_rgb565_eleven_sixteenths_blend_fast_path =
          ZenoniaFontFastPathState::Unchecked;
  std::uint64_t
      zenonia_rgb565_eleven_sixteenths_blend_fast_path_calls = 0;
  std::uint64_t
      zenonia_rgb565_eleven_sixteenths_blend_fast_path_pixels = 0;
  ZenoniaFontFastPathState zenonia_byte_threshold_fast_path =
      ZenoniaFontFastPathState::Unchecked;
  std::uint64_t zenonia_byte_threshold_fast_path_calls = 0;
  std::uint64_t zenonia_byte_threshold_fast_path_pixels = 0;

  explicit Impl(PortableInterpreterHost &host_)
      : host(host_), pending_halt(host_.pending_halt_reason_ref()) {
    direct_memory = host.portable_direct_memory();
    direct_memory_null_segment_size =
        host.portable_direct_memory_null_segment_size();
    // The direct-mapped L1 contains only pointers to immutable translated
    // blocks already owned by `cache`.  Room loads revisit those blocks in
    // tight bursts; avoiding the unordered-map lookup keeps that dispatch
    // work off the transition's critical path.  Cache invalidation clears L1
    // before any guest code can be retranslated, so this does not alter guest
    // execution or self-modifying-code semantics.
    block_l1_enabled =
        std::getenv("TOUCHHLE_DISABLE_INTERPRETER_BLOCK_L1") == nullptr;
    cache_profile_enabled =
        std::getenv("TOUCHHLE_INTERPRETER_CACHE_PROFILE") != nullptr;
    // Room transitions discover thousands of blocks in a short burst. Grow
    // the dispatcher table once instead of repeatedly rehashing it on the
    // guest thread while a new room is becoming visible.
    cache.reserve(1U << 16);
    cache_bucket_count = cache.bucket_count();
    if (const char *value =
            std::getenv("TOUCHHLE_INTERPRETER_BLOCK_CAP")) {
      block_cap = static_cast<std::size_t>(std::strtoull(value, nullptr, 10));
    }
    aot_profile_enabled = std::getenv("TOUCHHLE_AOT_PROFILE") != nullptr;
    native_reg_arithmetic_enabled =
        std::getenv("TOUCHHLE_DISABLE_NATIVE_REG_ARITH") == nullptr;
    native_arithmetic_store_enabled =
        std::getenv("TOUCHHLE_DISABLE_NATIVE_ARITH_STORE_PAIR") == nullptr;
    native_nzcv_store_enabled =
        std::getenv("TOUCHHLE_DISABLE_NATIVE_NZCV_STORE_PAIR") == nullptr;
    native_memory_load_store_enabled =
        std::getenv("TOUCHHLE_DISABLE_NATIVE_MEMORY_LOAD_STORE") == nullptr;
    native_arithmetic_memory_load_enabled =
        std::getenv("TOUCHHLE_DISABLE_NATIVE_ARITH_MEMORY_LOAD") == nullptr;
    sampled_profile_enabled =
        std::getenv("TOUCHHLE_GUEST_PC_PROFILE") != nullptr;
    if (const char *value =
            std::getenv("TOUCHHLE_GUEST_PC_PROFILE_TRIGGER_FILE")) {
      sampled_profile_trigger_file = value;
    }
    sampled_profile_active = sampled_profile_trigger_file.empty();
    if (const char *value =
            std::getenv("TOUCHHLE_GUEST_PC_PROFILE_SHIFT")) {
      sampled_profile_shift =
          std::min<unsigned>(30, std::strtoul(value, nullptr, 10));
    }
    sampled_profile_mask = (std::uint64_t{1} << sampled_profile_shift) - 1;
    if (const char *value =
            std::getenv("TOUCHHLE_GUEST_PC_PROFILE_SAMPLES")) {
      sampled_profile_target =
          std::max<std::uint64_t>(1, std::strtoull(value, nullptr, 10));
    }
    perf_report_enabled =
        std::getenv("TOUCHHLE_INTERPRETER_PERF") != nullptr;
    opcode_profile_enabled =
        std::getenv("TOUCHHLE_IR_OPCODE_PROFILE") != nullptr;
    if (opcode_profile_enabled) {
      opcode_counts.resize(
          static_cast<std::size_t>(IR::Opcode::NUM_OPCODE));
    }
    perf_report_start = std::chrono::steady_clock::now();
    if (std::getenv("TOUCHHLE_Z3_DISABLE_SCALED_ADD_HLE") != nullptr) {
      zenonia_font_scaled_add_fast_path =
          ZenoniaFontFastPathState::Disabled;
    }
    if (std::getenv("TOUCHHLE_Z3_DISABLE_ALPHA_ADD_HLE") != nullptr) {
      zenonia_font_alpha_add_fast_path =
          ZenoniaFontFastPathState::Disabled;
    }
    if (std::getenv("TOUCHHLE_Z3_DISABLE_MATRIX_BLEND_HLE") != nullptr) {
      zenonia_font_matrix_blend_fast_path =
          ZenoniaFontFastPathState::Disabled;
    }
    if (std::getenv("TOUCHHLE_Z3_DISABLE_AVERAGE_BLEND_HLE") != nullptr) {
      zenonia_font_average_blend_fast_path =
          ZenoniaFontFastPathState::Disabled;
    }
    if (std::getenv("TOUCHHLE_Z3_DISABLE_RLE_SCAN_HLE") != nullptr) {
      zenonia_font_rle_scan_fast_path =
          ZenoniaFontFastPathState::Disabled;
    }
    if (std::getenv(
            "TOUCHHLE_Z3_DISABLE_RGB565_EIGHTH_BLEND_HLE") != nullptr) {
      zenonia_rgb565_eighth_blend_fast_path =
          ZenoniaFontFastPathState::Disabled;
    }
    if (std::getenv(
            "TOUCHHLE_Z3_DISABLE_RGB565_ELEVEN_SIXTEENTHS_HLE") != nullptr) {
      zenonia_rgb565_eleven_sixteenths_blend_fast_path =
          ZenoniaFontFastPathState::Disabled;
    }
    if (std::getenv(
            "TOUCHHLE_Z3_DISABLE_BYTE_THRESHOLD_HLE") != nullptr) {
      zenonia_byte_threshold_fast_path =
          ZenoniaFontFastPathState::Disabled;
    }
    aot_init();
  }

  __attribute__((always_inline)) inline bool direct_memory_range_is_valid(std::uint32_t address,
                                                                          std::size_t size) const {
    constexpr std::uint64_t kAddressSpaceSize = std::uint64_t{1} << 32;
    const std::uint64_t start = address;
    return direct_memory != nullptr && start >= direct_memory_null_segment_size &&
           start <= kAddressSpaceSize - size;
  }

  template <typename T>
  __attribute__((always_inline)) inline bool direct_memory_read(std::uint32_t address, T &value) const {
    if (!direct_memory_range_is_valid(address, sizeof(T))) return false;
    std::memcpy(&value, direct_memory + address, sizeof(T));
    return true;
  }

  template <typename T>
  __attribute__((always_inline)) inline T guest_read(std::uint32_t address) {
    if constexpr (sizeof(T) == 1) {
      return host.MemoryRead8(address);
    } else if constexpr (sizeof(T) == 2) {
      return host.MemoryRead16(address);
    } else if constexpr (sizeof(T) == 4) {
      return host.MemoryRead32(address);
    } else {
      static_assert(sizeof(T) == 1 || sizeof(T) == 2 || sizeof(T) == 4);
    }
  }

  template <typename T>
  __attribute__((always_inline)) inline void guest_write(std::uint32_t address, T value) {
    if constexpr (sizeof(T) == 1) {
      host.MemoryWrite8(address, value);
    } else if constexpr (sizeof(T) == 2) {
      host.MemoryWrite16(address, value);
    } else if constexpr (sizeof(T) == 4) {
      host.MemoryWrite32(address, value);
    } else {
      static_assert(sizeof(T) == 1 || sizeof(T) == 2 || sizeof(T) == 4);
    }
  }

  void report_hot_blocks() const {
    std::vector<std::pair<std::uint64_t, std::uint64_t>> hottest;
    hottest.reserve(cache.size());
    std::unordered_map<std::uint64_t, std::uint64_t> sequence_counts;
    for (const auto &[key, block] : cache) {
      if (block->execution_count != 0) {
        hottest.emplace_back(key, block->execution_count);
        for (std::size_t i = 0; i + 1 < block->instructions.size(); ++i) {
          const auto first = static_cast<std::uint64_t>(
              block->instructions[i].opcode);
          const auto second = static_cast<std::uint64_t>(
              block->instructions[i + 1].opcode);
          const std::uint64_t pair_key = first | (second << 16);
          sequence_counts[pair_key] += block->execution_count;
          if (i + 2 < block->instructions.size()) {
            const auto third = static_cast<std::uint64_t>(
                block->instructions[i + 2].opcode);
            const std::uint64_t triple_key =
                first | (second << 16) | (third << 32) |
                (std::uint64_t{1} << 63);
            sequence_counts[triple_key] += block->execution_count;
          }
        }
      }
    }
    const std::size_t count = std::min<std::size_t>(64, hottest.size());
    std::partial_sort(
        hottest.begin(), hottest.begin() + count, hottest.end(),
        [](const auto &a, const auto &b) { return a.second > b.second; });
    std::fprintf(stderr,
                 "Z3AOT report blocks=%llu unique=%zu top=%zu "
                 "native_blocks=%llu native_spans=%llu "
                 "native_hits=%llu native_ir=%llu\n",
                 static_cast<unsigned long long>(profiled_blocks),
                 hottest.size(), count,
                 static_cast<unsigned long long>(native_blocks),
                 static_cast<unsigned long long>(native_spans_built),
                 static_cast<unsigned long long>(native_span_hits),
                 static_cast<unsigned long long>(native_instructions));
    for (std::size_t i = 0; i < count; ++i) {
      const A32::LocationDescriptor loc{
          IR::LocationDescriptor{hottest[i].first}};
      const auto block_it = cache.find(hottest[i].first);
      const CachedBlock *const block =
          block_it == cache.end() ? nullptr : block_it->second.get();
      std::fprintf(stderr,
                   "Z3AOT block pc=%08x thumb=%u hash=%016llx count=%llu "
                   "ir=%zu native_ir=%zu cond=%u\n",
                   loc.PC(), loc.TFlag() ? 1U : 0U,
                   static_cast<unsigned long long>(hottest[i].first),
                   static_cast<unsigned long long>(hottest[i].second),
                   block == nullptr ? 0 : block->instructions.size(),
                   block == nullptr ? 0 : block->native_instruction_count,
                   block == nullptr
                       ? 0U
                       : static_cast<unsigned>(block->condition));
      if (block != nullptr && i < 16) {
        std::fprintf(stderr, "Z3AOT block_ir pc=%08x ops=", loc.PC());
        for (std::size_t j = 0; j < block->instructions.size(); ++j) {
          std::fprintf(stderr, "%s%s",
                       j == 0 ? "" : ",",
                       IR::GetNameOf(
                           block->instructions[j].opcode)
                           .c_str());
        }
        std::fprintf(stderr, "\n");
      }
    }
    std::vector<std::pair<std::uint64_t, std::uint64_t>> sequences(
        sequence_counts.begin(), sequence_counts.end());
    const std::size_t sequence_count =
        std::min<std::size_t>(32, sequences.size());
    std::partial_sort(
        sequences.begin(), sequences.begin() + sequence_count,
        sequences.end(),
        [](const auto &a, const auto &b) { return a.second > b.second; });
    for (std::size_t i = 0; i < sequence_count; ++i) {
      const std::uint64_t encoded = sequences[i].first;
      const auto first = static_cast<IR::Opcode>(encoded & 0xffffU);
      const auto second =
          static_cast<IR::Opcode>((encoded >> 16) & 0xffffU);
      if ((encoded >> 63) != 0) {
        const auto third =
            static_cast<IR::Opcode>((encoded >> 32) & 0xffffU);
        std::fprintf(
            stderr, "Z3AOT sequence len=3 ops=%s,%s,%s count=%llu\n",
            IR::GetNameOf(first).c_str(), IR::GetNameOf(second).c_str(),
            IR::GetNameOf(third).c_str(),
            static_cast<unsigned long long>(sequences[i].second));
      } else {
        std::fprintf(
            stderr, "Z3AOT sequence len=2 ops=%s,%s count=%llu\n",
            IR::GetNameOf(first).c_str(), IR::GetNameOf(second).c_str(),
            static_cast<unsigned long long>(sequences[i].second));
      }
    }
  }

  void report_sampled_hot_blocks() const {
    std::vector<std::pair<std::uint64_t, std::uint64_t>> hottest(
        block_counts.begin(), block_counts.end());
    const std::size_t count = std::min<std::size_t>(64, hottest.size());
    std::partial_sort(
        hottest.begin(), hottest.begin() + count, hottest.end(),
        [](const auto &a, const auto &b) { return a.second > b.second; });
    std::fprintf(
        stderr,
        "Z3SAMPLE report blocks=%llu samples=%llu shift=%u unique=%zu top=%zu\n",
        static_cast<unsigned long long>(sampled_profile_blocks),
        static_cast<unsigned long long>(sampled_profile_samples),
        sampled_profile_shift, block_counts.size(), count);
    for (std::size_t i = 0; i < count; ++i) {
      const A32::LocationDescriptor loc{
          IR::LocationDescriptor{hottest[i].first}};
      std::fprintf(stderr,
                   "Z3SAMPLE block pc=%08x thumb=%u hash=%016llx count=%llu\n",
                   loc.PC(), loc.TFlag() ? 1U : 0U,
                   static_cast<unsigned long long>(hottest[i].first),
                   static_cast<unsigned long long>(hottest[i].second));
    }
  }

  void record_perf(std::size_t ir_instructions,
                   std::size_t guest_cycles) {
    if (!perf_report_enabled) return;
    ++perf_blocks;
    perf_ir_instructions += ir_instructions;
    perf_guest_cycles += guest_cycles;
    if ((perf_blocks & 0xffffU) != 0) return;

    const auto now = std::chrono::steady_clock::now();
    const double seconds =
        std::chrono::duration<double>(now - perf_report_start).count();
    if (seconds < 5.0) return;
    std::fprintf(
        stderr,
        "Z3PERF seconds=%.3f blocks=%llu ir=%llu cycles=%llu "
        "blocks_s=%.0f ir_s=%.0f cache=%zu\n",
        seconds, static_cast<unsigned long long>(perf_blocks),
        static_cast<unsigned long long>(perf_ir_instructions),
        static_cast<unsigned long long>(perf_guest_cycles),
        double(perf_blocks) / seconds,
        double(perf_ir_instructions) / seconds, cache.size());
    perf_blocks = 0;
    perf_ir_instructions = 0;
    perf_guest_cycles = 0;
    perf_report_start = now;
  }

  void report_opcode_profile() const {
    std::vector<std::pair<std::uint64_t, IR::Opcode>> hottest;
    hottest.reserve(opcode_counts.size());
    for (std::size_t i = 0; i < opcode_counts.size(); ++i) {
      if (opcode_counts[i] != 0) {
        hottest.emplace_back(
            opcode_counts[i], static_cast<IR::Opcode>(i));
      }
    }
    const std::size_t count =
        std::min<std::size_t>(32, hottest.size());
    std::partial_sort(
        hottest.begin(), hottest.begin() + count, hottest.end(),
        [](const auto &a, const auto &b) { return a.first > b.first; });
    std::fprintf(
        stderr,
        "Z3OPCODE samples=%llu sampled_ir=%llu unique=%zu top=%zu\n",
        static_cast<unsigned long long>(opcode_profile_samples),
        static_cast<unsigned long long>(std::accumulate(
            opcode_counts.begin(), opcode_counts.end(), std::uint64_t{0})),
        hottest.size(), count);
    for (std::size_t i = 0; i < count; ++i) {
      std::fprintf(
          stderr, "Z3OPCODE rank=%zu opcode=%s count=%llu\n", i + 1,
          IR::GetNameOf(hottest[i].second).c_str(),
          static_cast<unsigned long long>(hottest[i].first));
    }
  }

  void maybe_activate_sampled_profile() {
    if (!sampled_profile_enabled || sampled_profile_active ||
        sampled_profile_reported) {
      return;
    }
    if ((++sampled_profile_trigger_poll_blocks & 0xfffffU) != 0) return;
    if (std::FILE *file =
            std::fopen(sampled_profile_trigger_file.c_str(), "rb")) {
      std::fclose(file);
      sampled_profile_active = true;
      std::fprintf(stderr,
                   "Z3SAMPLE activated trigger=%s shift=%u target=%llu\n",
                   sampled_profile_trigger_file.c_str(),
                   sampled_profile_shift,
                   static_cast<unsigned long long>(sampled_profile_target));
    }
  }

  A32::LocationDescriptor descriptor(bool step = false) const {
    return A32::LocationDescriptor{regs[15], A32::PSR{cpsr}, A32::FPSCR{fpscr}, step};
  }

  void set_location(IR::LocationDescriptor raw) {
    const A32::LocationDescriptor loc{raw};
    regs[15] = loc.PC();
    cpsr = (cpsr & ~A32::LocationDescriptor::CPSR_MODE_MASK) |
           (loc.CPSR().Value() & A32::LocationDescriptor::CPSR_MODE_MASK);
    fpscr = (fpscr & ~A32::LocationDescriptor::FPSCR_MODE_MASK) |
            (loc.FPSCR().Value() & A32::LocationDescriptor::FPSCR_MODE_MASK);
  }

  static bool consumes_result(const PreparedInstruction &instruction,
                              unsigned argument, unsigned producer_name) {
    const std::uint8_t bit = std::uint8_t(1U << argument);
    return (instruction.result_mask & bit) != 0 &&
           static_cast<unsigned>(instruction.payloads[argument]) ==
               producer_name;
  }

  static bool is_zero_extend(const PreparedInstruction &instruction) {
    using O = IR::Opcode;
    return instruction.opcode == O::ZeroExtendByteToWord ||
           instruction.opcode == O::ZeroExtendHalfToWord ||
           instruction.opcode == O::ZeroExtendWordToLong;
  }

  void build_native_plan(CachedBlock &block) {
    using O = IR::Opcode;
    block.native_spans.assign(block.instructions.size(), 0);
    if (!native_reg_arithmetic_enabled &&
        !native_arithmetic_store_enabled &&
        !native_nzcv_store_enabled &&
        !native_memory_load_store_enabled &&
        !native_arithmetic_memory_load_enabled) {
      return;
    }
    for (std::size_t i = 0; i < block.instructions.size();) {
      if (native_arithmetic_memory_load_enabled &&
          i + 4 < block.instructions.size()) {
        const PreparedInstruction &first = block.instructions[i];
        const PreparedInstruction &arithmetic = block.instructions[i + 1];
        const PreparedInstruction &load = block.instructions[i + 2];
        const PreparedInstruction &extend = block.instructions[i + 3];
        const PreparedInstruction &store = block.instructions[i + 4];
        const bool arithmetic_uses_register =
            consumes_result(arithmetic, 0, first.name) ||
            consumes_result(arithmetic, 1, first.name);
        const bool is_arithmetic =
            arithmetic.opcode == O::Add32 || arithmetic.opcode == O::Sub32;
        const bool is_memory_load =
            load.opcode == O::A32ReadMemory8 ||
            load.opcode == O::A32ReadMemory16 ||
            load.opcode == O::A32ReadMemory32;
        if (first.opcode == O::A32GetRegister && is_arithmetic &&
            is_memory_load && is_zero_extend(extend) &&
            store.opcode == O::A32SetRegister && arithmetic_uses_register &&
            consumes_result(load, 1, arithmetic.name) &&
            consumes_result(extend, 0, load.name) &&
            consumes_result(store, 1, extend.name)) {
          block.native_spans[i] =
              kNativeRegArithmeticMemoryLoadExtendStore;
          block.native_instruction_count += 5;
          ++native_spans_built;
          i += 5;
          continue;
        }
      }
      if (native_arithmetic_memory_load_enabled &&
          i + 3 < block.instructions.size()) {
        const PreparedInstruction &arithmetic = block.instructions[i];
        const PreparedInstruction &load = block.instructions[i + 1];
        const PreparedInstruction &extend = block.instructions[i + 2];
        const PreparedInstruction &store = block.instructions[i + 3];
        const bool is_arithmetic =
            arithmetic.opcode == O::Add32 || arithmetic.opcode == O::Sub32;
        const bool is_memory_load =
            load.opcode == O::A32ReadMemory8 ||
            load.opcode == O::A32ReadMemory16 ||
            load.opcode == O::A32ReadMemory32;
        if (is_arithmetic && is_memory_load && is_zero_extend(extend) &&
            store.opcode == O::A32SetRegister &&
            consumes_result(load, 1, arithmetic.name) &&
            consumes_result(extend, 0, load.name) &&
            consumes_result(store, 1, extend.name)) {
          block.native_spans[i] = kNativeArithmeticMemoryLoadExtendStore;
          block.native_instruction_count += 4;
          ++native_spans_built;
          i += 4;
          continue;
        }
      }
      if (native_memory_load_store_enabled &&
          i + 2 < block.instructions.size()) {
        const PreparedInstruction &load = block.instructions[i];
        const PreparedInstruction &extend = block.instructions[i + 1];
        const PreparedInstruction &store = block.instructions[i + 2];
        const bool is_memory_load =
            load.opcode == O::A32ReadMemory8 ||
            load.opcode == O::A32ReadMemory16 ||
            load.opcode == O::A32ReadMemory32;
        if (is_memory_load && is_zero_extend(extend) &&
            store.opcode == O::A32SetRegister &&
            consumes_result(extend, 0, load.name) &&
            consumes_result(store, 1, extend.name)) {
          block.native_spans[i] = kNativeMemoryLoadExtendStore;
          block.native_instruction_count += 3;
          ++native_spans_built;
          i += 3;
          continue;
        }
      }
      if (native_arithmetic_memory_load_enabled &&
          i + 3 < block.instructions.size()) {
        const PreparedInstruction &first = block.instructions[i];
        const PreparedInstruction &arithmetic = block.instructions[i + 1];
        const PreparedInstruction &load = block.instructions[i + 2];
        const PreparedInstruction &extend = block.instructions[i + 3];
        const bool arithmetic_uses_register =
            consumes_result(arithmetic, 0, first.name) ||
            consumes_result(arithmetic, 1, first.name);
        const bool is_arithmetic =
            arithmetic.opcode == O::Add32 || arithmetic.opcode == O::Sub32;
        const bool is_memory_load =
            load.opcode == O::A32ReadMemory8 ||
            load.opcode == O::A32ReadMemory16 ||
            load.opcode == O::A32ReadMemory32;
        if (first.opcode == O::A32GetRegister && is_arithmetic &&
            is_memory_load && is_zero_extend(extend) &&
            arithmetic_uses_register &&
            consumes_result(load, 1, arithmetic.name) &&
            consumes_result(extend, 0, load.name)) {
          block.native_spans[i] = kNativeRegArithmeticMemoryLoadExtend;
          block.native_instruction_count += 4;
          ++native_spans_built;
          i += 4;
          continue;
        }
      }
      if (native_arithmetic_memory_load_enabled &&
          i + 2 < block.instructions.size()) {
        const PreparedInstruction &arithmetic = block.instructions[i];
        const PreparedInstruction &load = block.instructions[i + 1];
        const PreparedInstruction &extend = block.instructions[i + 2];
        const bool is_arithmetic =
            arithmetic.opcode == O::Add32 || arithmetic.opcode == O::Sub32;
        const bool is_memory_load =
            load.opcode == O::A32ReadMemory8 ||
            load.opcode == O::A32ReadMemory16 ||
            load.opcode == O::A32ReadMemory32;
        if (is_arithmetic && is_memory_load && is_zero_extend(extend) &&
            consumes_result(load, 1, arithmetic.name) &&
            consumes_result(extend, 0, load.name)) {
          block.native_spans[i] = kNativeArithmeticMemoryLoadExtend;
          block.native_instruction_count += 3;
          ++native_spans_built;
          i += 3;
          continue;
        }
      }
      if (native_memory_load_store_enabled &&
          i + 1 < block.instructions.size()) {
        const PreparedInstruction &load = block.instructions[i];
        const PreparedInstruction &extend = block.instructions[i + 1];
        const bool is_memory_load =
            load.opcode == O::A32ReadMemory8 ||
            load.opcode == O::A32ReadMemory16 ||
            load.opcode == O::A32ReadMemory32;
        if (is_memory_load && is_zero_extend(extend) &&
            consumes_result(extend, 0, load.name)) {
          block.native_spans[i] = kNativeMemoryLoadExtend;
          block.native_instruction_count += 2;
          ++native_spans_built;
          i += 2;
          continue;
        }
      }
      if (native_arithmetic_memory_load_enabled &&
          i + 3 < block.instructions.size()) {
        const PreparedInstruction &first = block.instructions[i];
        const PreparedInstruction &second = block.instructions[i + 1];
        const PreparedInstruction &third = block.instructions[i + 2];
        const PreparedInstruction &fourth = block.instructions[i + 3];
        const bool second_is_arithmetic =
            second.opcode == O::Add32 || second.opcode == O::Sub32;
        const bool load_is_operand =
            consumes_result(third, 1, second.name);
        const bool store_consumes_load =
            consumes_result(fourth, 1, third.name);
        const bool is_memory_load =
            third.opcode == O::A32ReadMemory8 ||
            third.opcode == O::A32ReadMemory16 ||
            third.opcode == O::A32ReadMemory32;
        if (first.opcode == O::A32GetRegister && second_is_arithmetic &&
            is_memory_load && fourth.opcode == O::A32SetRegister &&
            load_is_operand && store_consumes_load) {
          block.native_spans[i] = kNativeRegArithmeticMemoryLoadStore;
          block.native_instruction_count += 4;
          ++native_spans_built;
          i += 4;
          continue;
        }
      }
      if (native_arithmetic_memory_load_enabled &&
          i + 2 < block.instructions.size()) {
        const PreparedInstruction &arithmetic = block.instructions[i];
        const PreparedInstruction &load = block.instructions[i + 1];
        const PreparedInstruction &store = block.instructions[i + 2];
        const bool is_arithmetic =
            arithmetic.opcode == O::Add32 ||
            arithmetic.opcode == O::Sub32;
        const bool is_memory_load =
            load.opcode == O::A32ReadMemory8 ||
            load.opcode == O::A32ReadMemory16 ||
            load.opcode == O::A32ReadMemory32;
        if (is_arithmetic && is_memory_load &&
            store.opcode == O::A32SetRegister &&
            consumes_result(load, 1, arithmetic.name) &&
            consumes_result(store, 1, load.name)) {
          block.native_spans[i] = kNativeArithmeticMemoryLoadStore;
          block.native_instruction_count += 3;
          ++native_spans_built;
          i += 3;
          continue;
        }
      }
      if (native_memory_load_store_enabled &&
          i + 1 < block.instructions.size()) {
        const PreparedInstruction &load = block.instructions[i];
        const PreparedInstruction &store = block.instructions[i + 1];
        const bool is_memory_load =
            load.opcode == O::A32ReadMemory8 ||
            load.opcode == O::A32ReadMemory16 ||
            load.opcode == O::A32ReadMemory32;
        if (is_memory_load && store.opcode == O::A32SetRegister &&
            consumes_result(store, 1, load.name)) {
          block.native_spans[i] = kNativeMemoryLoadStore;
          block.native_instruction_count += 2;
          ++native_spans_built;
          i += 2;
          continue;
        }
      }
      if (native_reg_arithmetic_enabled &&
          i + 2 < block.instructions.size()) {
        const PreparedInstruction &first = block.instructions[i];
        const PreparedInstruction &second = block.instructions[i + 1];
        const PreparedInstruction &third = block.instructions[i + 2];
        const bool second_is_arithmetic =
            second.opcode == O::Add32 || second.opcode == O::Sub32;
        const bool load_is_operand =
            consumes_result(second, 0, first.name) ||
            consumes_result(second, 1, first.name);
        const bool store_consumes_arithmetic =
            consumes_result(third, 1, second.name);
        if (first.opcode == O::A32GetRegister && second_is_arithmetic &&
            third.opcode == O::A32SetRegister && load_is_operand &&
            store_consumes_arithmetic) {
          block.native_spans[i] = kNativeRegArithmeticStore;
          block.native_instruction_count += 3;
          ++native_spans_built;
          i += 3;
          continue;
        }
      }
      if (native_arithmetic_store_enabled &&
          i + 1 < block.instructions.size()) {
        const PreparedInstruction &arithmetic = block.instructions[i];
        const PreparedInstruction &store = block.instructions[i + 1];
        const bool is_arithmetic =
            arithmetic.opcode == O::Add32 ||
            arithmetic.opcode == O::Sub32;
        if (is_arithmetic && store.opcode == O::A32SetRegister &&
            consumes_result(store, 1, arithmetic.name)) {
          block.native_spans[i] = kNativeArithmeticStore;
          block.native_instruction_count += 2;
          ++native_spans_built;
          i += 2;
          continue;
        }
      }
      if (native_nzcv_store_enabled &&
          i + 1 < block.instructions.size()) {
        const PreparedInstruction &get_nzcv = block.instructions[i];
        const PreparedInstruction &set_nzcv = block.instructions[i + 1];
        if (get_nzcv.opcode == O::GetNZCVFromOp &&
            set_nzcv.opcode == O::A32SetCpsrNZCV &&
            consumes_result(set_nzcv, 0, get_nzcv.name)) {
          block.native_spans[i] = kNativeNzcvStore;
          block.native_instruction_count += 2;
          ++native_spans_built;
          i += 2;
          continue;
        }
      }
      ++i;
    }
  }

  bool zenonia_font_loop_signature_matches() {
    // This is the hottest inner loop in the canonical Zenonia 3 armv7
    // executable (CGxBFont::DrawEngFont). Keep the fast path self-gating so a
    // different app, executable revision, or relocated code cannot enter it
    // merely because it executes the same virtual address.
    return host.MemoryRead32(0x000c2ac4) == 0xbfac4591U &&
           host.MemoryRead32(0x000c2ac8) == 0x0c00f04fU &&
           host.MemoryRead32(0x000c2acc) == 0x0c01f04fU &&
           host.MemoryRead32(0x000c2ad0) == 0xbfb445b1U &&
           host.MemoryRead32(0x000c2afe) == 0xcb01f811U &&
           host.MemoryRead32(0x000c2b02) == 0x0901f109U &&
           host.MemoryRead32(0x000c2b08) == 0x301cf834U &&
           host.MemoryRead32(0x000c2c56) == 0x3002f8bdU &&
           host.MemoryRead32(0x000c2c5c) == 0xaf32f47fU &&
           host.MemoryRead32(0x000c2c60) == 0xb001e6e8U;
  }

  bool zenonia_font_rle_scan_signature_matches() {
    return zenonia_font_loop_signature_matches() &&
           host.MemoryRead32(0x000c2a34) == 0xe001f891U &&
           host.MemoryRead32(0x000c2a38) == 0xc000f891U &&
           host.MemoryRead32(0x000c2a3c) == 0x2c0eea4cU &&
           host.MemoryRead32(0x000c2a44) == 0xc002f8bdU &&
           host.MemoryRead32(0x000c2a52) == 0xc002f8bdU &&
           host.MemoryRead32(0x000c2a70) == 0xc002f8bdU &&
           host.MemoryRead32(0x000c2a7e) == 0xc002f8bdU &&
           host.MemoryRead32(0x000c2a96) == 0xc002f8bdU &&
           host.MemoryRead32(0x000c2ab0) == 0xfc8cfa1fU;
  }

  bool zenonia_rgb565_eighth_blend_signature_matches() {
    return host.MemoryRead32(0x000c3370) == 0xcc02f833U &&
           host.MemoryRead32(0x000c3374) == 0x7e18f24cU &&
           host.MemoryRead32(0x000c337c) == 0x7edef24fU &&
           host.MemoryRead32(0x000c3384) == 0x0c6cea4fU &&
           host.MemoryRead32(0x000c338c) == 0xcc02f823U &&
           host.MemoryRead32(0x000c3390) == 0x39fff109U &&
           host.MemoryRead32(0x000c339c) == 0x38011864U &&
           host.MemoryRead32(0x000c33a4) == 0x46a94623U &&
           host.MemoryRead32(0x000c34fc) == 0xe7f346a9U &&
           host.MemoryRead32(0x000c3500) == 0xa0e1bd30U;
  }

  bool zenonia_rgb565_eleven_sixteenths_blend_signature_matches() {
    return zenonia_rgb565_eighth_blend_signature_matches() &&
           host.MemoryRead32(0x000c33aa) == 0xec02f832U &&
           host.MemoryRead32(0x000c33ae) == 0x7c18f24cU &&
           host.MemoryRead32(0x000c33b6) == 0x7cdef24fU &&
           host.MemoryRead32(0x000c33be) == 0x0c6cea4fU &&
           host.MemoryRead32(0x000c33c2) == 0x03d3eb0cU &&
           host.MemoryRead32(0x000c33c6) == 0x6c10f248U &&
           host.MemoryRead32(0x000c33ce) == 0x1c1ceb03U &&
           host.MemoryRead32(0x000c33d2) == 0xcc02f822U &&
           host.MemoryRead32(0x000c33d6) == 0x39fff109U &&
           host.MemoryRead32(0x000c33e2) == 0x38011864U &&
           host.MemoryRead32(0x000c33ea) == 0x46a94622U;
  }

  bool zenonia_byte_threshold_signature_matches() {
    return host.MemoryRead32(0x000bb66c) == 0x9003f81cU &&
           host.MemoryRead32(0x000bb670) == 0xf189fa4fU &&
           host.MemoryRead32(0x000bb674) == 0x0e01ebc4U &&
           host.MemoryRead32(0x000bb678) == 0x1002f91cU &&
           host.MemoryRead32(0x000bb680) == 0x0109ebc4U &&
           host.MemoryRead32(0x000bb684) == 0x1002f80cU &&
           host.MemoryRead32(0x000bb688) == 0x0c01f10cU &&
           host.MemoryRead32(0x000bb690) == 0x36016869U &&
           host.MemoryRead32(0x000bb698) == 0x45b0185bU &&
           host.MemoryRead32(0x000bb6a4) == 0x8d70e8bdU;
  }

  bool zenonia_font_command_signature_matches() {
    // Palette-copy command stream used by the same canonical
    // CGxBFont::DrawEngFont implementation. These checks cover the prologue,
    // command decoder, unrolled copy loop, and epilogue.
    return host.MemoryRead32(0x000c289a) == 0xb500a0e1U &&
           host.MemoryRead32(0x000c28a0) == 0x0943ea4fU &&
           host.MemoryRead32(0x000c28a4) == 0xe001f891U &&
           host.MemoryRead32(0x000c28b8) == 0x7efff64fU &&
           host.MemoryRead32(0x000c28be) == 0x80a3f000U &&
           host.MemoryRead32(0x000c28c2) == 0xc002f8bdU &&
           host.MemoryRead32(0x000c290e) == 0xf00ce8dfU &&
           host.MemoryRead32(0x000c291c) == 0xcb01f811U &&
           host.MemoryRead32(0x000c29fc) == 0x3002f8bdU &&
           host.MemoryRead32(0x000c2a08) == 0xbd00b001U;
  }

  bool zenonia_font_min_blend_signature_matches() {
    // Component-wise minimum RGB565 blend loop used by the canonical
    // CGxBFont::DrawEngFont. Cover the enclosing command stream as well as the
    // loop body and exit so this cannot activate for a merely similar block.
    return host.MemoryRead32(0x000bdd64) == 0x4d70e92dU &&
           host.MemoryRead32(0x000bdd68) == 0x4680b086U &&
           host.MemoryRead32(0x000bdd98) == 0xf8914651U &&
           host.MemoryRead32(0x000bde08) == 0x9c0d9b05U &&
           host.MemoryRead32(0x000bde0c) == 0xbfac429aU &&
           host.MemoryRead32(0x000bde24) == 0xc002f895U &&
           host.MemoryRead32(0x000bde2c) == 0xe01cf834U &&
           host.MemoryRead32(0x000bde40) == 0xbfa845ccU &&
           host.MemoryRead32(0x000bde52) == 0x0e1ff00eU &&
           host.MemoryRead32(0x000bde66) == 0xc000f8a0U &&
           host.MemoryRead32(0x000bde70) == 0x3cfff101U &&
           host.MemoryRead32(0x000bde78) == 0x7cfff64fU &&
           host.MemoryRead32(0x000bde7c) == 0xd1c34561U &&
           host.MemoryRead32(0x000bde80) == 0xb006e783U;
  }

  bool zenonia_font_scaled_add_signature_matches() {
    // Saturating scaled-add RGB565 blend loop from the same canonical font
    // renderer. Include its command decoder, loop body, and rejoin sequence.
    return host.MemoryRead32(0x000bd646) == 0x9c129811U &&
           host.MemoryRead32(0x000bd64a) == 0x4690005bU &&
           host.MemoryRead32(0x000bd66c) == 0xe001f891U &&
           host.MemoryRead32(0x000bd674) == 0x290eea4cU &&
           host.MemoryRead32(0x000bd6b4) == 0x98139c04U &&
           host.MemoryRead32(0x000bd6d8) == 0x98119b09U &&
           host.MemoryRead32(0x000bd6dc) == 0xbfac429aU &&
           host.MemoryRead32(0x000bd6f6) == 0xc002f895U &&
           host.MemoryRead32(0x000bd6fe) == 0x901cf833U &&
           host.MemoryRead32(0x000bd708) == 0xfe00fb0cU &&
           host.MemoryRead32(0x000bd722) == 0xc000f8cdU &&
           host.MemoryRead32(0x000bd740) == 0x0f3ff1bcU &&
           host.MemoryRead32(0x000bd752) == 0x2cc0ea4cU &&
           host.MemoryRead32(0x000bd77c) == 0x34028023U &&
           host.MemoryRead32(0x000bd784) == 0x3cfff101U &&
           host.MemoryRead32(0x000bd78c) == 0x7cfff64fU &&
           host.MemoryRead32(0x000bd790) == 0xd1a14561U &&
           host.MemoryRead32(0x000bd794) == 0xb00ae764U;
  }

  bool zenonia_font_alpha_add_signature_matches() {
    // Alpha-scaled saturating RGB565 loop reached by DrawEngFont's packed
    // command decoder.  This is the transition-time hot loop: verify both its
    // setup and complete body before replacing any guest instructions.
    // The enclosing scaled-add loop is a stronger version-specific identity
    // check than individual Thumb words here, and is already used by the
    // adjacent fast path.  This exact PC is only consumed after that check.
    return zenonia_font_scaled_add_signature_matches();
  }

  bool zenonia_font_matrix_blend_signature_matches() {
    // Table-driven RGB565 blend loop from the canonical DrawEngFont routine.
    // It combines four masked destination components with four masked source
    // components. The masks and arithmetic-shift counts are selected by the
    // caller's blend mode. Cover the function prologue, command decoder,
    // complete inner loop, tail, and rejoin point.
    return host.MemoryRead32(0x000bd79c) == 0x4d70e92dU &&
           host.MemoryRead32(0x000bd7a0) == 0xf8ddb085U &&
           host.MemoryRead32(0x000bd7c4) == 0xf0402c00U &&
           host.MemoryRead32(0x000bd8c8) == 0xf6479e01U &&
           host.MemoryRead32(0x000bd8dc) == 0x90d8f8dfU &&
           host.MemoryRead32(0x000bd8e0) == 0xc001f89aU &&
           host.MemoryRead32(0x000bd8f0) == 0x501cf830U &&
           host.MemoryRead32(0x000bd8f4) == 0x1c02f836U &&
           host.MemoryRead32(0x000bd90c) == 0xc001f99eU &&
           host.MemoryRead32(0x000bd994) == 0xcc02f826U &&
           host.MemoryRead32(0x000bd998) == 0x3cfff108U &&
           host.MemoryRead32(0x000bd9a2) == 0x7cfff64fU &&
           host.MemoryRead32(0x000bd9ac) == 0xe761d196U &&
           host.MemoryRead32(0x000bd9b0) == 0xe8bdb005U;
  }

  bool zenonia_font_average_blend_signature_matches() {
    // Masked half-add RGB565 loop used by the canonical font renderer.
    return host.MemoryRead32(0x000bfbc4) == 0x4570e92dU &&
           host.MemoryRead32(0x000bfbc8) == 0x5018f8bdU &&
           host.MemoryRead32(0x000bfbde) == 0xe001f891U &&
           host.MemoryRead32(0x000bfbe2) == 0xc000f891U &&
           host.MemoryRead32(0x000bfc02) == 0x4f00f419U &&
           host.MemoryRead32(0x000bfc20) == 0xc001f891U &&
           host.MemoryRead32(0x000bfc24) == 0x72def24fU &&
           host.MemoryRead32(0x000bfc2c) == 0xc01cf836U &&
           host.MemoryRead32(0x000bfc34) == 0x0c6cea4fU &&
           host.MemoryRead32(0x000bfc3c) == 0xcc02f829U &&
           host.MemoryRead32(0x000bfc40) == 0x3cfff10eU &&
           host.MemoryRead32(0x000bfc4a) == 0x7cfff64fU &&
           host.MemoryRead32(0x000bfc50) == 0x0902f109U &&
           host.MemoryRead32(0x000bfc54) == 0xe7bdd1e4U &&
           host.MemoryRead32(0x000bfc58) == 0x8570e8bdU;
  }

  bool zenonia_font_clipped_average_blend_signature_matches() {
    // Clipped variant of the same RGB565 half-add loop. This path is used
    // heavily while room labels and combat UI overlap a map edge.
    return zenonia_font_average_blend_signature_matches() &&
           host.MemoryRead32(0x000bfc94) == 0xe001f891U &&
           host.MemoryRead32(0x000bfc98) == 0xc000f891U &&
           host.MemoryRead32(0x000bfc9c) == 0x290eea4cU &&
           host.MemoryRead32(0x000bfcfa) == 0x45de9e0cU &&
           host.MemoryRead32(0x000bfd00) == 0x0c00f04fU &&
           host.MemoryRead32(0x000bfd04) == 0x0c01f04fU &&
           host.MemoryRead32(0x000bfd1a) == 0xc002f891U &&
           host.MemoryRead32(0x000bfd24) == 0xc01cf836U &&
           host.MemoryRead32(0x000bfd2c) == 0x0c6cea4fU &&
           host.MemoryRead32(0x000bfd34) == 0xc000f8a2U &&
           host.MemoryRead32(0x000bfd40) == 0x3cfff109U &&
           host.MemoryRead32(0x000bfd48) == 0x7cfff64fU &&
           host.MemoryRead32(0x000bfd4c) == 0xd1d445e1U &&
           host.MemoryRead32(0x000bfd50) == 0xb005e79aU;
  }

  static std::uint16_t min_rgb565(std::uint16_t source,
                                  std::uint16_t destination) {
    return std::uint16_t(
        std::min<std::uint16_t>(source & 0xf800U, destination & 0xf800U) |
        std::min<std::uint16_t>(source & 0x07e0U, destination & 0x07e0U) |
        std::min<std::uint16_t>(source & 0x001fU, destination & 0x001fU));
  }

  bool run_zenonia_font_min_blend_loop() {
    constexpr std::uint32_t kLoopPc = 0x000bde08U;
    constexpr std::uint32_t kLoopExitPc = 0x000bdd8aU;
    if (regs[15] != kLoopPc || (cpsr & (1U << 5)) == 0) return false;

    if (zenonia_font_min_blend_fast_path ==
        ZenoniaFontFastPathState::Unchecked) {
      zenonia_font_min_blend_fast_path =
          zenonia_font_min_blend_signature_matches()
              ? ZenoniaFontFastPathState::Enabled
              : ZenoniaFontFastPathState::Disabled;
      if (zenonia_font_min_blend_fast_path ==
          ZenoniaFontFastPathState::Enabled) {
        std::fprintf(
            stderr,
            "Zenonia3 HLE: enabled native DrawEngFont RGB565 min blend\n");
      }
    }
    if (zenonia_font_min_blend_fast_path !=
        ZenoniaFontFastPathState::Enabled) {
      return false;
    }

    std::uint32_t destination = regs[0];
    std::uint32_t column = regs[2];
    std::uint32_t source_base = regs[5];
    const std::uint32_t palette = guest_read<std::uint32_t>(regs[13]);
    const std::uint32_t right_clip =
        guest_read<std::uint32_t>(regs[13] + 0x14);
    const std::uint32_t left_clip =
        guest_read<std::uint32_t>(regs[13] + 0x34);
    std::uint32_t remaining =
        std::uint32_t(static_cast<std::uint16_t>(regs[1])) + 1U;
    std::uint64_t blended_pixels = 0;

    while (remaining != 0 && !pending_halt) {
      const bool drawable =
          static_cast<std::int32_t>(column) >=
              static_cast<std::int32_t>(left_clip) &&
          static_cast<std::int32_t>(column) <
              static_cast<std::int32_t>(right_clip);
      if (drawable) {
        const std::uint8_t palette_index =
            guest_read<std::uint8_t>(source_base + 2);
        const std::uint16_t source =
            guest_read<std::uint16_t>(palette +
                                      std::uint32_t(palette_index) * 2U);
        const std::uint16_t current = guest_read<std::uint16_t>(destination);
        guest_write<std::uint16_t>(destination, min_rgb565(source, current));
        ++blended_pixels;
        host.AddTicks(28);
      } else {
        host.AddTicks(18);
      }

      destination += 2;
      column += 1;
      source_base += 1;
      --remaining;
      if (host.GetTicksRemaining() == 0 && remaining != 0) break;
    }

    regs[0] = destination;
    regs[1] = remaining == 0
                  ? 0xffffU
                  : static_cast<std::uint16_t>(remaining - 1U);
    regs[2] = column;
    regs[5] = source_base;
    regs[12] = 0xffffU;
    // Match the `cmp r1, #0xffff` that controls the guest loop tail.
    cpsr = (cpsr & 0x0fffffffU) |
           (remaining == 0 ? 0x60000000U : 0x80000000U);
    regs[15] = remaining == 0 ? kLoopExitPc : kLoopPc;

    ++zenonia_font_min_blend_fast_path_calls;
    zenonia_font_min_blend_fast_path_pixels += blended_pixels;
    if (aot_profile_enabled &&
        (zenonia_font_min_blend_fast_path_calls == 1 ||
         (zenonia_font_min_blend_fast_path_calls & 0x3fffU) == 0)) {
      std::fprintf(
          stderr,
          "Z3HLE min-blend calls=%llu pixels=%llu last_pixels=%llu "
          "remaining=%u\n",
          static_cast<unsigned long long>(
              zenonia_font_min_blend_fast_path_calls),
          static_cast<unsigned long long>(
              zenonia_font_min_blend_fast_path_pixels),
          static_cast<unsigned long long>(blended_pixels), remaining);
    }
    return true;
  }

  static std::int32_t scaled_rgb565_component(std::uint32_t component,
                                              std::uint32_t factor) {
    // ARM MUL keeps the low 32 bits and ASR #8 interprets that result as
    // signed. Express both steps without signed-overflow undefined behavior.
    const std::uint32_t product = component * factor;
    return static_cast<std::int32_t>(product) >> 8;
  }

  static std::uint16_t scaled_add_rgb565(std::uint16_t source,
                                         std::uint16_t destination,
                                         std::uint32_t factor) {
    const auto add_and_saturate =
        [factor](std::uint32_t source_component,
                 std::uint32_t destination_component,
                 std::int32_t maximum) {
          const std::uint32_t sum_bits =
              destination_component +
              static_cast<std::uint32_t>(
                  scaled_rgb565_component(source_component, factor));
          const std::int32_t sum = static_cast<std::int32_t>(sum_bits);
          return sum >= maximum ? std::uint32_t(maximum) : sum_bits;
        };

    const std::uint32_t red =
        add_and_saturate(source >> 11, destination >> 11, 31);
    const std::uint32_t green =
        add_and_saturate((source >> 5) & 0x3fU,
                         (destination >> 5) & 0x3fU, 63);
    const std::uint32_t blue =
        add_and_saturate(source & 0x1fU, destination & 0x1fU, 31);
    return static_cast<std::uint16_t>(
        (red << 11) | (green << 5) | blue);
  }

  bool run_zenonia_font_scaled_add_loop() {
    constexpr std::uint32_t kLoopPc = 0x000bd6d8U;
    constexpr std::uint32_t kLoopExitPc = 0x000bd660U;
    if (regs[15] != kLoopPc || (cpsr & (1U << 5)) == 0) return false;

    if (zenonia_font_scaled_add_fast_path ==
        ZenoniaFontFastPathState::Unchecked) {
      zenonia_font_scaled_add_fast_path =
          zenonia_font_scaled_add_signature_matches()
              ? ZenoniaFontFastPathState::Enabled
              : ZenoniaFontFastPathState::Disabled;
      if (zenonia_font_scaled_add_fast_path ==
          ZenoniaFontFastPathState::Enabled) {
        std::fprintf(
            stderr,
            "Zenonia3 HLE: enabled native DrawEngFont scaled RGB565 add\n");
      }
    }
    if (zenonia_font_scaled_add_fast_path !=
        ZenoniaFontFastPathState::Enabled) {
      return false;
    }

    std::uint32_t destination = regs[4];
    std::uint32_t column = regs[2];
    std::uint32_t source_base = regs[5];
    const std::uint32_t palette = guest_read<std::uint32_t>(regs[13] + 0x04);
    const std::uint32_t right_clip =
        guest_read<std::uint32_t>(regs[13] + 0x24);
    const std::uint32_t left_clip =
        guest_read<std::uint32_t>(regs[13] + 0x44);
    const std::uint32_t factor = guest_read<std::uint32_t>(regs[13] + 0x54);
    std::uint32_t remaining =
        std::uint32_t(static_cast<std::uint16_t>(regs[1])) + 1U;
    std::uint64_t blended_pixels = 0;

    while (remaining != 0 && !pending_halt) {
      const bool drawable =
          static_cast<std::int32_t>(column) >=
              static_cast<std::int32_t>(left_clip) &&
          static_cast<std::int32_t>(column) <
              static_cast<std::int32_t>(right_clip);
      if (drawable) {
        const std::uint8_t palette_index =
            guest_read<std::uint8_t>(source_base + 2);
        const std::uint16_t source =
            guest_read<std::uint16_t>(palette +
                                      std::uint32_t(palette_index) * 2U);
        const std::uint16_t current = guest_read<std::uint16_t>(destination);
        guest_write<std::uint16_t>(
            destination, scaled_add_rgb565(source, current, factor));
        ++blended_pixels;
        host.AddTicks(48);
      } else {
        host.AddTicks(18);
      }

      destination += 2;
      column += 1;
      source_base += 1;
      --remaining;
      if (host.GetTicksRemaining() == 0 && remaining != 0) break;
    }

    regs[0] = factor;
    regs[1] = remaining == 0
                  ? 0xffffU
                  : static_cast<std::uint16_t>(remaining - 1U);
    regs[2] = column;
    regs[4] = destination;
    regs[5] = source_base;
    regs[12] = 0xffffU;
    cpsr = (cpsr & 0x0fffffffU) |
           (remaining == 0 ? 0x60000000U : 0x80000000U);
    regs[15] = remaining == 0 ? kLoopExitPc : kLoopPc;

    ++zenonia_font_scaled_add_fast_path_calls;
    zenonia_font_scaled_add_fast_path_pixels += blended_pixels;
    if (aot_profile_enabled &&
        (zenonia_font_scaled_add_fast_path_calls == 1 ||
         (zenonia_font_scaled_add_fast_path_calls & 0x3fffU) == 0)) {
      std::fprintf(
          stderr,
          "Z3HLE scaled-add calls=%llu pixels=%llu last_pixels=%llu "
          "remaining=%u factor=%u\n",
          static_cast<unsigned long long>(
              zenonia_font_scaled_add_fast_path_calls),
          static_cast<unsigned long long>(
              zenonia_font_scaled_add_fast_path_pixels),
          static_cast<unsigned long long>(blended_pixels), remaining, factor);
    }
    return true;
  }

  bool run_zenonia_font_alpha_add_loop() {
    constexpr std::uint32_t kLoopPc = 0x000bd46aU;
    constexpr std::uint32_t kLoopExitPc = 0x000bd41cU;
    if (regs[15] != kLoopPc || (cpsr & (1U << 5)) == 0) return false;

    if (zenonia_font_alpha_add_fast_path ==
        ZenoniaFontFastPathState::Unchecked) {
      zenonia_font_alpha_add_fast_path =
          zenonia_font_alpha_add_signature_matches()
              ? ZenoniaFontFastPathState::Enabled
              : ZenoniaFontFastPathState::Disabled;
      if (zenonia_font_alpha_add_fast_path ==
          ZenoniaFontFastPathState::Enabled) {
        std::fprintf(
            stderr,
            "Zenonia3 HLE: enabled native DrawEngFont alpha RGB565 add\n");
      }
    }
    if (zenonia_font_alpha_add_fast_path !=
        ZenoniaFontFastPathState::Enabled) {
      return false;
    }

    std::uint32_t destination = regs[0];
    std::uint32_t source_cursor = regs[4];
    const std::uint32_t palette = regs[10];
    const std::uint32_t factor = regs[8];
    std::uint32_t remaining =
        std::uint32_t(static_cast<std::uint16_t>(regs[1])) + 1U;
    std::uint32_t current = regs[3];
    std::uint32_t source = regs[9];
    std::uint32_t product = regs[14];
    std::uint32_t result = regs[12];
    std::uint64_t blended_pixels = 0;

    while (remaining != 0 && !pending_halt) {
      const std::uint8_t palette_index =
          guest_read<std::uint8_t>(source_cursor + 1U);
      current = guest_read<std::uint16_t>(destination - 2U);
      source = guest_read<std::uint16_t>(
          palette + std::uint32_t(palette_index) * 2U);
      result = scaled_add_rgb565(static_cast<std::uint16_t>(source),
                                 static_cast<std::uint16_t>(current), factor);
      product = (source & 0x1fU) * factor;
      guest_write<std::uint16_t>(destination - 2U,
                                 static_cast<std::uint16_t>(result));
      ++blended_pixels;
      host.AddTicks(48);

      destination += 2U;
      source_cursor += 1U;
      --remaining;
      if (host.GetTicksRemaining() == 0 && remaining != 0) break;
    }

    regs[0] = destination;
    regs[1] = remaining == 0
                  ? 0xffffU
                  : static_cast<std::uint16_t>(remaining - 1U);
    regs[2] = (result >> 11) & 0x1fU;
    regs[3] = current;
    regs[4] = source_cursor;
    regs[9] = source;
    regs[12] = result;
    regs[14] = product;
    // Match `cmp r1, #0xffff` at the tail of the guest loop.
    cpsr = (cpsr & 0x0fffffffU) |
           (remaining == 0 ? 0x60000000U : 0x80000000U);
    regs[15] = remaining == 0 ? kLoopExitPc : kLoopPc;

    ++zenonia_font_alpha_add_fast_path_calls;
    zenonia_font_alpha_add_fast_path_pixels += blended_pixels;
    if (aot_profile_enabled &&
        (zenonia_font_alpha_add_fast_path_calls == 1 ||
         (zenonia_font_alpha_add_fast_path_calls & 0x3fffU) == 0)) {
      std::fprintf(
          stderr,
          "Z3HLE alpha-add calls=%llu pixels=%llu last_pixels=%llu "
          "remaining=%u factor=%u\n",
          static_cast<unsigned long long>(
              zenonia_font_alpha_add_fast_path_calls),
          static_cast<unsigned long long>(
              zenonia_font_alpha_add_fast_path_pixels),
          static_cast<unsigned long long>(blended_pixels), remaining, factor);
    }
    return true;
  }

  static std::uint32_t arm_asr_register(std::uint32_t value,
                                        std::uint32_t amount) {
    amount &= 0xffU;
    if (amount == 0) return value;
    if (amount >= 32) {
      return (value & 0x80000000U) != 0 ? 0xffffffffU : 0U;
    }
    return static_cast<std::uint32_t>(
        static_cast<std::int32_t>(value) >> amount);
  }

  bool run_zenonia_font_matrix_blend_loop() {
    constexpr std::uint32_t kLoopPc = 0x000bd8dcU;
    constexpr std::uint32_t kLoopExitPc = 0x000bd874U;
    // Thumb high-register ADD reads PC as the current instruction address + 4
    // (without the word alignment used by LDR literal).
    constexpr std::uint32_t kMaskTable = 0x0017243cU;
    constexpr std::uint32_t kShiftTable = 0x0017252cU;
    if (regs[15] != kLoopPc || (cpsr & (1U << 5)) == 0) return false;

    if (zenonia_font_matrix_blend_fast_path ==
        ZenoniaFontFastPathState::Unchecked) {
      zenonia_font_matrix_blend_fast_path =
          zenonia_font_matrix_blend_signature_matches()
              ? ZenoniaFontFastPathState::Enabled
              : ZenoniaFontFastPathState::Disabled;
      if (zenonia_font_matrix_blend_fast_path ==
          ZenoniaFontFastPathState::Enabled) {
        std::fprintf(
            stderr,
            "Zenonia3 HLE: enabled native DrawEngFont matrix RGB565 blend\n");
      }
    }
    if (zenonia_font_matrix_blend_fast_path !=
        ZenoniaFontFastPathState::Enabled) {
      return false;
    }

    const std::uint32_t mode = regs[11];
    if (mode >= 16U) return false;

    const std::uint32_t palette = guest_read<std::uint32_t>(regs[13]);
    const std::uint32_t mask_base = kMaskTable + mode * 16U;
    const std::uint32_t shift_base = kShiftTable + mode * 8U;
    std::array<std::uint16_t, 8> masks{};
    std::array<std::uint8_t, 8> shifts{};
    for (std::uint32_t i = 0; i < 8; ++i) {
      masks[i] = guest_read<std::uint16_t>(mask_base + i * 2U);
      shifts[i] = guest_read<std::uint8_t>(shift_base + i);
    }

    std::uint32_t destination_cursor = regs[6];
    std::uint32_t source_cursor = regs[10];
    std::uint32_t remaining =
        std::uint32_t(static_cast<std::uint16_t>(regs[8])) + 1U;
    std::uint32_t last_source = regs[5];
    std::uint32_t last_destination = regs[1];
    std::uint32_t last_sum = regs[2];
    std::uint32_t last_masked = regs[9];
    std::uint64_t blended_pixels = 0;

    while (remaining != 0 && !pending_halt) {
      const std::uint8_t palette_index =
          guest_read<std::uint8_t>(source_cursor + 1U);
      const std::uint16_t source =
          guest_read<std::uint16_t>(palette +
                                    std::uint32_t(palette_index) * 2U);
      const std::uint16_t destination =
          guest_read<std::uint16_t>(destination_cursor - 2U);

      std::uint32_t sum = 0;
      for (std::uint32_t i = 0; i < 4; ++i) {
        const std::uint32_t masked =
            std::uint32_t(destination) & masks[i];
        sum += arm_asr_register(masked, shifts[i]);
        last_masked = masked;
      }
      for (std::uint32_t i = 4; i < 8; ++i) {
        const std::uint32_t masked =
            std::uint32_t(source) & masks[i];
        sum += arm_asr_register(masked, shifts[i]);
        last_masked = masked;
      }
      guest_write<std::uint16_t>(destination_cursor - 2U,
                                 static_cast<std::uint16_t>(sum));

      last_source = source;
      last_destination = destination;
      last_sum = sum;
      destination_cursor += 2U;
      source_cursor += 1U;
      --remaining;
      ++blended_pixels;
      host.AddTicks(53);
      if (host.GetTicksRemaining() == 0 && remaining != 0) break;
    }

    regs[0] = palette;
    regs[1] = last_destination;
    regs[2] = last_sum;
    regs[3] = mask_base;
    regs[4] = mode * 16U;
    regs[5] = last_source;
    regs[6] = destination_cursor;
    regs[8] = remaining == 0
                  ? 0xffffU
                  : static_cast<std::uint16_t>(remaining - 1U);
    regs[9] = last_masked;
    regs[10] = source_cursor;
    regs[12] = 0xffffU;
    regs[14] = shift_base;
    cpsr = (cpsr & 0x0fffffffU) |
           (remaining == 0 ? 0x60000000U : 0x80000000U);
    regs[15] = remaining == 0 ? kLoopExitPc : kLoopPc;

    ++zenonia_font_matrix_blend_fast_path_calls;
    zenonia_font_matrix_blend_fast_path_pixels += blended_pixels;
    if (aot_profile_enabled &&
        (zenonia_font_matrix_blend_fast_path_calls == 1 ||
         (zenonia_font_matrix_blend_fast_path_calls & 0x3fffU) == 0)) {
      std::fprintf(
          stderr,
          "Z3HLE matrix-blend calls=%llu pixels=%llu last_pixels=%llu "
          "remaining=%u mode=%u\n",
          static_cast<unsigned long long>(
              zenonia_font_matrix_blend_fast_path_calls),
          static_cast<unsigned long long>(
              zenonia_font_matrix_blend_fast_path_pixels),
          static_cast<unsigned long long>(blended_pixels), remaining, mode);
    }
    return true;
  }

  bool run_zenonia_font_average_blend_loop() {
    constexpr std::uint32_t kLoopPc = 0x000bfc20U;
    constexpr std::uint32_t kLoopExitPc = 0x000bfbd4U;
    constexpr std::uint16_t kHalfAddMask = 0xf7deU;
    if (regs[15] != kLoopPc || (cpsr & (1U << 5)) == 0) return false;

    if (zenonia_font_average_blend_fast_path ==
        ZenoniaFontFastPathState::Unchecked) {
      zenonia_font_average_blend_fast_path =
          zenonia_font_average_blend_signature_matches()
              ? ZenoniaFontFastPathState::Enabled
              : ZenoniaFontFastPathState::Disabled;
      if (zenonia_font_average_blend_fast_path ==
          ZenoniaFontFastPathState::Enabled) {
        std::fprintf(
            stderr,
            "Zenonia3 HLE: enabled native DrawEngFont RGB565 half-add blend\n");
      }
    }
    if (zenonia_font_average_blend_fast_path !=
        ZenoniaFontFastPathState::Enabled) {
      return false;
    }

    std::uint32_t source_cursor = regs[1];
    const std::uint32_t palette = regs[6];
    std::uint32_t destination_cursor = regs[9];
    const std::uint32_t constant_half =
        (regs[5] & kHalfAddMask) >> 1U;
    std::uint32_t remaining =
        std::uint32_t(static_cast<std::uint16_t>(regs[14])) + 1U;
    std::uint32_t last_value = regs[12];
    std::uint64_t blended_pixels = 0;

    while (remaining != 0 && !pending_halt) {
      const std::uint8_t palette_index =
          guest_read<std::uint8_t>(source_cursor + 1U);
      const std::uint16_t source =
          guest_read<std::uint16_t>(palette +
                                    std::uint32_t(palette_index) * 2U);
      last_value =
          ((std::uint32_t(source) & kHalfAddMask) >> 1U) +
          constant_half;
      guest_write<std::uint16_t>(destination_cursor - 2U,
                                 static_cast<std::uint16_t>(last_value));

      source_cursor += 1U;
      destination_cursor += 2U;
      --remaining;
      ++blended_pixels;
      host.AddTicks(15);
      if (host.GetTicksRemaining() == 0 && remaining != 0) break;
    }

    regs[1] = source_cursor;
    regs[2] = kHalfAddMask;
    regs[3] = regs[5] & kHalfAddMask;
    regs[9] = destination_cursor;
    regs[12] = 0xffffU;
    regs[14] = remaining == 0
                   ? 0xffffU
                   : static_cast<std::uint16_t>(remaining - 1U);
    cpsr = (cpsr & 0x0fffffffU) |
           (remaining == 0 ? 0x60000000U : 0x80000000U);
    regs[15] = remaining == 0 ? kLoopExitPc : kLoopPc;

    ++zenonia_font_average_blend_fast_path_calls;
    zenonia_font_average_blend_fast_path_pixels += blended_pixels;
    if (aot_profile_enabled &&
        (zenonia_font_average_blend_fast_path_calls == 1 ||
         (zenonia_font_average_blend_fast_path_calls & 0x3fffU) == 0)) {
      std::fprintf(
          stderr,
          "Z3HLE half-add calls=%llu pixels=%llu last_pixels=%llu "
          "remaining=%u\n",
          static_cast<unsigned long long>(
              zenonia_font_average_blend_fast_path_calls),
          static_cast<unsigned long long>(
              zenonia_font_average_blend_fast_path_pixels),
          static_cast<unsigned long long>(blended_pixels), remaining);
    }
    return true;
  }

  bool run_zenonia_font_clipped_average_blend_loop() {
    constexpr std::uint32_t kLoopPc = 0x000bfcfaU;
    constexpr std::uint32_t kLoopExitPc = 0x000bfc88U;
    constexpr std::uint16_t kHalfAddMask = 0xf7deU;
    if (regs[15] != kLoopPc || (cpsr & (1U << 5)) == 0) return false;

    if (zenonia_font_clipped_average_blend_fast_path ==
        ZenoniaFontFastPathState::Unchecked) {
      zenonia_font_clipped_average_blend_fast_path =
          zenonia_font_clipped_average_blend_signature_matches()
              ? ZenoniaFontFastPathState::Enabled
              : ZenoniaFontFastPathState::Disabled;
      if (zenonia_font_clipped_average_blend_fast_path ==
          ZenoniaFontFastPathState::Enabled) {
        std::fprintf(
            stderr,
            "Zenonia3 HLE: enabled native clipped RGB565 half-add blend\n");
      }
    }
    if (zenonia_font_clipped_average_blend_fast_path !=
        ZenoniaFontFastPathState::Enabled) {
      return false;
    }

    std::uint32_t source_cursor = regs[1];
    std::uint32_t destination_cursor = regs[2];
    std::uint32_t column = regs[14];
    // Guest 0xbfcfa draws when [sp+0x30] <= column < r11.
    const std::uint32_t left_clip =
        guest_read<std::uint32_t>(regs[13] + 0x30U);
    const std::uint32_t right_clip = regs[11];
    const std::uint32_t palette =
        guest_read<std::uint32_t>(regs[13] + 0x08U);
    const std::uint32_t constant_masked =
        guest_read<std::uint32_t>(regs[13] + 0x04U) & kHalfAddMask;
    const std::uint32_t constant_half = constant_masked >> 1U;
    std::uint32_t remaining =
        std::uint32_t(static_cast<std::uint16_t>(regs[9])) + 1U;
    std::uint32_t last_value = regs[12];
    bool last_drawable = false;
    std::uint64_t blended_pixels = 0;

    while (remaining != 0 && !pending_halt) {
      last_drawable =
          static_cast<std::int32_t>(column) >=
              static_cast<std::int32_t>(left_clip) &&
          static_cast<std::int32_t>(column) <
              static_cast<std::int32_t>(right_clip);
      if (last_drawable) {
        const std::uint8_t palette_index =
            guest_read<std::uint8_t>(source_cursor + 2U);
        const std::uint16_t source =
            guest_read<std::uint16_t>(palette +
                                      std::uint32_t(palette_index) * 2U);
        last_value =
            ((std::uint32_t(source) & kHalfAddMask) >> 1U) +
            constant_half;
        guest_write<std::uint16_t>(destination_cursor,
                                   static_cast<std::uint16_t>(last_value));
        ++blended_pixels;
        host.AddTicks(28);
      } else {
        host.AddTicks(18);
      }

      source_cursor += 1U;
      destination_cursor += 2U;
      column += 1U;
      --remaining;
      if (host.GetTicksRemaining() == 0 && remaining != 0) break;
    }

    regs[1] = source_cursor;
    regs[2] = destination_cursor;
    regs[3] = last_drawable ? constant_masked : 0U;
    regs[6] = last_drawable ? palette : left_clip;
    regs[9] = remaining == 0
                  ? 0xffffU
                  : static_cast<std::uint16_t>(remaining - 1U);
    regs[12] = 0xffffU;
    regs[14] = column;
    cpsr = (cpsr & 0x0fffffffU) |
           (remaining == 0 ? 0x60000000U : 0x80000000U);
    regs[15] = remaining == 0 ? kLoopExitPc : kLoopPc;

    ++zenonia_font_clipped_average_blend_fast_path_calls;
    zenonia_font_clipped_average_blend_fast_path_pixels += blended_pixels;
    if (aot_profile_enabled &&
        (zenonia_font_clipped_average_blend_fast_path_calls == 1 ||
         (zenonia_font_clipped_average_blend_fast_path_calls & 0x3fffU) ==
             0)) {
      std::fprintf(
          stderr,
          "Z3HLE clipped-half-add calls=%llu pixels=%llu last_pixels=%llu "
          "remaining=%u\n",
          static_cast<unsigned long long>(
              zenonia_font_clipped_average_blend_fast_path_calls),
          static_cast<unsigned long long>(
              zenonia_font_clipped_average_blend_fast_path_pixels),
          static_cast<unsigned long long>(blended_pixels), remaining);
    }
    return true;
  }

  void set_nzcv_after_count_compare(std::uint16_t count) {
    // The loop rejoins guest code immediately after `cmp r3, #0`.
    // Count is unsigned 16-bit, so C is set and Z mirrors count == 0.
    cpsr = (cpsr & 0x0fffffffU) | 0x20000000U |
           (count == 0 ? 0x40000000U : 0U);
  }

  bool run_zenonia_set_fps_hook() {
    constexpr std::uint32_t kSetFpsPc = 0x00039e10U;
    if (regs[15] != kSetFpsPc || (cpsr & (1U << 5)) == 0) return false;
    const std::uint32_t app = regs[0];
    // Set 60 FPS: 1000 / 60 = 16ms frame interval at [app + 0xb4]
    guest_write<std::uint32_t>(app + 0xb4, 16);
    const std::uint32_t return_pc = regs[14];
    regs[15] = return_pc & ~1U;
    if ((return_pc & 1U) == 0) {
      cpsr &= ~(1U << 5);
    } else {
      cpsr |= (1U << 5);
    }
    return true;
  }

  bool run_zenonia_get_pzx_resource_hook() {
    constexpr std::uint32_t kGetPzxResourcePc = 0x0003d274U;
    if (regs[15] != kGetPzxResourcePc || (cpsr & (1U << 5)) == 0) return false;
    const std::uint32_t obj = regs[0];
    if (obj == 0) return false;
    regs[0] = guest_read<std::uint32_t>(obj + 8);
    const std::uint32_t return_pc = regs[14];
    regs[15] = return_pc & ~1U;
    if ((return_pc & 1U) == 0) {
      cpsr &= ~(1U << 5);
    } else {
      cpsr |= (1U << 5);
    }
    return true;
  }

  bool run_zenonia_get_pzx_mgr_singleton_hook() {
    constexpr std::uint32_t kGetSingletonPc = 0x000ba7dcU;
    if (regs[15] != kGetSingletonPc || (cpsr & (1U << 5)) == 0) return false;
    const std::uint32_t offset = guest_read<std::uint32_t>(0x000ba7e8U);
    const std::uint32_t ptr_addr = 0x000ba7e0U + offset;
    const std::uint32_t singleton = guest_read<std::uint32_t>(ptr_addr);
    if (singleton == 0) return false;
    regs[0] = singleton + 8;
    const std::uint32_t return_pc = regs[14];
    regs[15] = return_pc & ~1U;
    if ((return_pc & 1U) == 0) {
      cpsr &= ~(1U << 5);
    } else {
      cpsr |= (1U << 5);
    }
    return true;
  }

  bool run_zenonia_get_screen_pos_hook() {
    constexpr std::uint32_t kGetScreenPosPc = 0x0006e7c4U;
    if (regs[15] != kGetScreenPosPc || (cpsr & (1U << 5)) == 0) return false;
    const std::uint32_t out_point = regs[0];
    const std::uint32_t map_ptr = regs[1];
    const std::uint32_t world_pt = regs[2];
    if (out_point == 0 || map_ptr == 0) return false;

    const std::int16_t map_x = static_cast<std::int16_t>(guest_read<std::uint16_t>(map_ptr + 0xf2));
    const std::int16_t map_y = static_cast<std::int16_t>(guest_read<std::uint16_t>(map_ptr + 0xf4));
    const std::int16_t world_x = static_cast<std::int16_t>(world_pt & 0xffffU);
    const std::int16_t world_y = static_cast<std::int16_t>(world_pt >> 16U);

    guest_write<std::uint16_t>(out_point, static_cast<std::uint16_t>(world_x - map_x));
    guest_write<std::uint16_t>(out_point + 2, static_cast<std::uint16_t>(world_y - map_y));

    const std::uint32_t return_pc = regs[14];
    regs[15] = return_pc & ~1U;
    if ((return_pc & 1U) == 0) {
      cpsr &= ~(1U << 5);
    } else {
      cpsr |= (1U << 5);
    }
    return true;
  }

  bool run_zenonia_pzx_bitstream_loop() {
    constexpr std::uint32_t kLoopPc = 0x000d21d2U;
    if (regs[15] != kLoopPc || (cpsr & (1U << 5)) == 0) return false;

    std::uint32_t bit_buf = regs[1];
    std::uint32_t bit_count = regs[2];
    std::uint32_t src_ptr = regs[5];
    std::uint32_t bytes_left = regs[4];

    // Entered only through `bls 0xd21d2`, so the body runs at least once and
    // the loop condition is exactly `bit_count <= 0x13` (r4 is a counter the
    // guest decrements but does not test here).
    std::uint32_t shifted = regs[12];
    do {
      const std::uint8_t byte = guest_read<std::uint8_t>(src_ptr++);
      if (!(!pending_halt)) return false;
      shifted = std::uint32_t(byte) << (bit_count & 0xffU);
      bit_buf |= shifted;
      bit_count += 8;
      bytes_left--;
      host.AddTicks(8);
    } while (bit_count <= 0x13U);

    regs[1] = bit_buf;
    regs[2] = bit_count;
    regs[4] = bytes_left;
    regs[5] = src_ptr;
    regs[12] = shifted;
    // Flags from the final `cmp r2, #0x13` with r2 > 0x13 (C set).
    cpsr = (cpsr & 0x0fffffffU) | nz_flags(bit_count - 0x13U, 32) | 0x20000000U;
    regs[15] = 0x000d21e6U;
    return true;
  }

  bool run_zenonia_pzx_copy_loop() {
    constexpr std::uint32_t kLoopPc = 0x000d23beU;
    if (regs[15] != kLoopPc || (cpsr & (1U << 5)) == 0) return false;

    const std::uint32_t sp = regs[13];
    const std::uint32_t src_base = regs[0];
    const std::uint32_t dst_base = guest_read<std::uint32_t>(sp);
    const std::uint32_t count = guest_read<std::uint32_t>(sp + 8);
    std::uint32_t idx = regs[14];

    // The guest loop is a forward byte copy used for LZ back-references, so
    // source and destination may overlap and must be copied byte by byte in
    // order (memcpy/memmove would not replicate the repeating pattern).
    if (idx >= count) return false;
    const std::size_t remaining = count - idx;
    std::uint8_t last = 0;
    if (direct_memory_range_is_valid(src_base + 2 + idx, remaining) &&
        direct_memory_range_is_valid(dst_base + 2 + idx, remaining)) {
      const std::uint8_t *src = direct_memory + src_base + 2 + idx;
      std::uint8_t *dst = direct_memory + dst_base + 2 + idx;
      for (std::size_t i = 0; i < remaining; ++i) {
        last = src[i];
        dst[i] = last;
      }
    } else {
      for (std::size_t i = 0; i < remaining; ++i) {
        last = guest_read<std::uint8_t>(src_base + 2 + idx + std::uint32_t(i));
        guest_write<std::uint8_t>(dst_base + 2 + idx + std::uint32_t(i), last);
      }
    }
    // Match the loop's exit state: r12 = last byte, r6 = destination base,
    // r9 = address of the last store minus 2, r3 = count, lr = count, and the
    // NZCV result of the final equal `cmp lr, r3` (Z and C set).
    regs[12] = last;
    regs[6] = dst_base;
    regs[9] = dst_base + count - 1;
    regs[3] = count;
    regs[14] = count;
    cpsr = (cpsr & 0x0fffffffU) | 0x60000000U;
    host.AddTicks(remaining * 2);

    regs[15] = 0x000d23daU;
    return true;
  }

  bool run_zenonia_font_subtractive_blend_loop() {
    constexpr std::uint32_t kLoopPc = 0x000c0196U;
    constexpr std::uint32_t kLoopRejoinPc = 0x000c0146U;
    if (regs[15] != kLoopPc || (cpsr & (1U << 5)) == 0) return false;

    std::uint32_t command_ptr = regs[0];
    std::uint32_t dest_ptr = regs[1];
    const std::uint32_t palette_ptr = regs[11];
    std::uint32_t count = regs[2] & 0xffffU;

    while (count != 0xffffU && !pending_halt) {
      const std::uint8_t palette_index = guest_read<std::uint8_t>(command_ptr + 2);
      const std::uint16_t dst_pixel = guest_read<std::uint16_t>(dest_ptr);
      const std::uint16_t src_pixel = guest_read<std::uint16_t>(palette_ptr + std::uint32_t(palette_index) * 2);

      const std::uint32_t dst_r = dst_pixel & 0xf800U;
      const std::uint32_t src_r = src_pixel & 0xf800U;
      const std::uint32_t out_r = dst_r > src_r ? (dst_r - src_r) : 0U;

      const std::uint32_t dst_g = dst_pixel & 0x07e0U;
      const std::uint32_t src_g = src_pixel & 0x07e0U;
      const std::uint32_t out_g = dst_g > src_g ? (dst_g - src_g) : 0U;

      const std::uint32_t dst_b = dst_pixel & 0x001fU;
      const std::uint32_t src_b = src_pixel & 0x001fU;
      const std::uint32_t out_b = dst_b > src_b ? (dst_b - src_b) : 0U;

      const std::uint16_t out_pixel = static_cast<std::uint16_t>(out_r | out_g | out_b);
      guest_write<std::uint16_t>(dest_ptr, out_pixel);

      dest_ptr += 2;
      command_ptr += 1;
      count = (count - 1) & 0xffffU;
      host.AddTicks(12);
    }

    regs[0] = command_ptr;
    regs[1] = dest_ptr;
    regs[2] = count;
    regs[15] = kLoopRejoinPc;
    return true;
  }

  static constexpr bool is_zenonia_hook_pc(std::uint32_t pc) {
    switch (pc) {
      case 0x000d21d2U: case 0x000d23beU: case 0x000c0196U: case 0x000c28a4U:
      case 0x000c2a34U: case 0x000c3370U: case 0x000c33aaU: case 0x000bb66cU:
      case 0x000c2ac4U: case 0x000bde08U: case 0x000bd6d8U: case 0x000bd46aU:
      case 0x000bd8dcU: case 0x000bfc20U: case 0x000bfcfaU:
        return true;
      default:
        return false;
    }
  }

  const bool zenonia_hooks_disabled =
      std::getenv("TOUCHHLE_Z3_DISABLE_ALL_HOOKS") != nullptr;
  // Test-only: comma-separated hook PCs to skip, e.g. "0xd21d2,0xd23be".
  const std::vector<std::uint32_t> zenonia_disabled_hook_pcs = [] {
    std::vector<std::uint32_t> pcs;
    if (const char *list = std::getenv("TOUCHHLE_Z3_DISABLE_HOOK_PCS")) {
      for (const char *p = list; *p;) {
        char *end = nullptr;
        pcs.push_back(static_cast<std::uint32_t>(std::strtoul(p, &end, 0)));
        if (end == p) break;
        p = *end == ',' ? end + 1 : end;
      }
    }
    return pcs;
  }();

  __attribute__((always_inline)) inline bool dispatch_zenonia_hook(std::uint32_t pc, bool single_step) {
    if (single_step || zenonia_hooks_disabled) return false;
    if (__builtin_expect(!zenonia_disabled_hook_pcs.empty(), 0) &&
        std::find(zenonia_disabled_hook_pcs.begin(),
                  zenonia_disabled_hook_pcs.end(),
                  pc) != zenonia_disabled_hook_pcs.end())
      return false;
    switch (pc) {
      case 0x000d21d2U:
        return run_zenonia_pzx_bitstream_loop();
      case 0x000d23beU:
        return run_zenonia_pzx_copy_loop();
      case 0x000c0196U:
        return run_zenonia_font_subtractive_blend_loop();
      case 0x000c28a4U:
        return run_zenonia_font_command_stream();
      case 0x000c2a34U:
        return run_zenonia_font_rle_scan_loop();
      case 0x000c3370U:
        return run_zenonia_rgb565_eighth_blend_loop();
      case 0x000c33aaU:
        return run_zenonia_rgb565_eleven_sixteenths_blend_loop();
      case 0x000bb66cU:
        return run_zenonia_byte_threshold_loop();
      case 0x000c2ac4U:
        return run_zenonia_font_loop();
      case 0x000bde08U:
        return run_zenonia_font_min_blend_loop();
      case 0x000bd6d8U:
        return run_zenonia_font_scaled_add_loop();
      case 0x000bd46aU:
        return run_zenonia_font_alpha_add_loop();
      case 0x000bd8dcU:
        return run_zenonia_font_matrix_blend_loop();
      case 0x000bfc20U:
        return run_zenonia_font_average_blend_loop();
      case 0x000bfcfaU:
        return run_zenonia_font_clipped_average_blend_loop();
      default:
        return false;
    }
  }

  bool run_zenonia_font_command_stream() {
    constexpr std::uint32_t kCommandPc = 0x000c28a4U;
    constexpr std::uint32_t kCopyResumePc = 0x000c2900U;
    constexpr std::uint32_t kExitPc = 0x000c2a08U;
    if (regs[15] != kCommandPc || (cpsr & (1U << 5)) == 0) return false;

    if (zenonia_font_command_fast_path ==
        ZenoniaFontFastPathState::Unchecked) {
      zenonia_font_command_fast_path =
          zenonia_font_command_signature_matches()
              ? ZenoniaFontFastPathState::Enabled
              : ZenoniaFontFastPathState::Disabled;
      if (zenonia_font_command_fast_path ==
          ZenoniaFontFastPathState::Enabled) {
        std::fprintf(
            stderr,
            "Zenonia3 HLE: enabled native DrawEngFont command stream\n");
      }
    }
    if (zenonia_font_command_fast_path !=
        ZenoniaFontFastPathState::Enabled) {
      return false;
    }

    std::uint32_t destination = regs[0];
    std::uint32_t stream = regs[1];
    const std::uint32_t palette = regs[2];
    const std::uint16_t command = guest_read<std::uint16_t>(stream);
    stream += 2;
    host.AddTicks(10);

    if (command == 0xffffU) {
      regs[1] = stream;
      regs[15] = kExitPc;
      ++zenonia_font_command_fast_path_calls;
      return true;
    }

    if (command == 0xfffeU) {
      destination += regs[9];
      regs[0] = destination;
      regs[1] = stream;
      regs[15] = kCommandPc;
      ++zenonia_font_command_fast_path_calls;
      return true;
    }

    if (static_cast<std::int16_t>(command) >= 0) {
      destination += std::uint32_t(command) * 2;
      regs[0] = destination;
      regs[1] = stream;
      regs[15] = kCommandPc;
      ++zenonia_font_command_fast_path_calls;
      return true;
    }

    std::uint16_t count = command & 0x7fffU;
    std::uint64_t copied_pixels = 0;
    while (count != 0 && !pending_halt) {
      const std::uint8_t palette_index = guest_read<std::uint8_t>(stream++);
      const std::uint16_t pixel =
          guest_read<std::uint16_t>(palette + std::uint32_t(palette_index) * 2);
      guest_write<std::uint16_t>(destination, pixel);
      destination += 2;
      count = static_cast<std::uint16_t>(count - 1);
      ++copied_pixels;
      host.AddTicks(10);
      if (host.GetTicksRemaining() == 0 && count != 0) break;
    }

    regs[0] = destination;
    regs[1] = stream;
    if (count == 0) {
      regs[15] = kCommandPc;
    } else {
      // Re-enter the original TBB copy loop with an architecturally valid
      // remaining-count local if this guest timeslice ended mid-command.
      guest_write<std::uint16_t>(regs[13] + 2, count);
      regs[15] = kCopyResumePc;
    }

    ++zenonia_font_command_fast_path_calls;
    zenonia_font_command_fast_path_pixels += copied_pixels;
    if (aot_profile_enabled &&
        (zenonia_font_command_fast_path_calls == 1 ||
         (zenonia_font_command_fast_path_calls & 0x3fffU) == 0)) {
      std::fprintf(
          stderr,
          "Z3HLE command calls=%llu pixels=%llu last_pixels=%llu remaining=%u\n",
          static_cast<unsigned long long>(
              zenonia_font_command_fast_path_calls),
          static_cast<unsigned long long>(
              zenonia_font_command_fast_path_pixels),
          static_cast<unsigned long long>(copied_pixels), count);
    }
    return true;
  }

  void set_nzcv_after_compare(std::uint32_t left, std::uint32_t right) {
    cpsr = (cpsr & 0x0fffffffU) | sub32(left, right, true).nzcv;
  }

  bool run_zenonia_font_rle_scan_loop() {
    constexpr std::uint32_t kLoopPc = 0x000c2a34U;
    constexpr std::uint32_t kDonePc = 0x000c2c62U;
    constexpr std::uint32_t kNegativeExitPc = 0x000c2c56U;
    if (regs[15] != kLoopPc || (cpsr & (1U << 5)) == 0) return false;

    if (zenonia_font_rle_scan_fast_path ==
        ZenoniaFontFastPathState::Unchecked) {
      zenonia_font_rle_scan_fast_path =
          zenonia_font_rle_scan_signature_matches()
              ? ZenoniaFontFastPathState::Enabled
              : ZenoniaFontFastPathState::Disabled;
      if (zenonia_font_rle_scan_fast_path ==
          ZenoniaFontFastPathState::Enabled) {
        std::fprintf(
            stderr,
            "Zenonia3 HLE: enabled native DrawEngFont RLE scan loop\n");
      }
    }
    if (zenonia_font_rle_scan_fast_path !=
        ZenoniaFontFastPathState::Enabled) {
      return false;
    }
    std::uint32_t destination = regs[0];
    std::uint32_t stream = regs[1];
    const std::uint32_t destination_stride = regs[10];
    const std::uint32_t row_limit = regs[8];
    const std::uint32_t negative_row_limit = regs[11];
    std::uint32_t column = regs[9];
    std::uint32_t row = regs[5];
    const std::uint32_t token_address = regs[13] + 2U;
    std::uint64_t scanned_tokens = 0;

    while (!pending_halt) {
      const std::uint16_t token = guest_read<std::uint16_t>(stream);
      guest_write<std::uint16_t>(token_address, token);
      regs[12] = token;
      regs[14] = 0xffffU;
      ++scanned_tokens;

      set_nzcv_after_compare(token, 0xffffU);
      if (token == 0xffffU) {
        regs[15] = kDonePc;
        host.AddTicks(8);
        break;
      }

      regs[14] = 0xfffeU;
      stream += 2U;
      set_nzcv_after_compare(token, 0xfffeU);
      std::uint64_t token_ticks;
      if (token == 0xfffeU) {
        row += 1U;
        set_nzcv_after_compare(row_limit, row);
        if (static_cast<std::int32_t>(row_limit) <=
            static_cast<std::int32_t>(row)) {
          regs[15] = kDonePc;
          token_ticks = 16;
          host.AddTicks(token_ticks);
          break;
        }
        destination += destination_stride;
        column = 0;
        token_ticks = 19;
      } else {
        const std::int32_t signed_token =
            static_cast<std::int16_t>(token);
        set_nzcv_after_compare(
            static_cast<std::uint32_t>(signed_token), 0);
        if (signed_token >= 0) {
          destination += std::uint32_t(token) * 2U;
          column += token;
          regs[12] = token;
          token_ticks = 24;
        } else {
          set_nzcv_after_compare(row, negative_row_limit);
          regs[14] = 0x7fffU;
          const std::uint16_t run = token & 0x7fffU;
          regs[12] = run;
          guest_write<std::uint16_t>(token_address, run);
          if (static_cast<std::int32_t>(row) >=
              static_cast<std::int32_t>(negative_row_limit)) {
            regs[15] = kNegativeExitPc;
            token_ticks = 23;
            host.AddTicks(token_ticks);
            break;
          }
          destination += std::uint32_t(run) * 2U;
          stream += run;
          token_ticks = 30;
        }
      }

      host.AddTicks(token_ticks);
      if (host.GetTicksRemaining() == 0) {
        regs[15] = kLoopPc;
        break;
      }
    }

    regs[0] = destination;
    regs[1] = stream;
    regs[5] = row;
    regs[9] = column;
    ++zenonia_font_rle_scan_fast_path_calls;
    zenonia_font_rle_scan_fast_path_tokens += scanned_tokens;
    if (aot_profile_enabled &&
        (zenonia_font_rle_scan_fast_path_calls == 1 ||
         (zenonia_font_rle_scan_fast_path_calls & 0x3fffU) == 0)) {
      std::fprintf(
          stderr,
          "Z3HLE rle-scan calls=%llu tokens=%llu last_tokens=%llu pc=%08x\n",
          static_cast<unsigned long long>(
              zenonia_font_rle_scan_fast_path_calls),
          static_cast<unsigned long long>(
              zenonia_font_rle_scan_fast_path_tokens),
          static_cast<unsigned long long>(scanned_tokens), regs[15]);
    }
    return true;
  }

  bool run_zenonia_rgb565_eighth_blend_loop() {
    constexpr std::uint32_t kPixelPc = 0x000c3370U;
    constexpr std::uint32_t kOuterTailPc = 0x000c339cU;
    constexpr std::uint32_t kExitPc = 0x000c3500U;
    if (regs[15] != kPixelPc || (cpsr & (1U << 5)) == 0) return false;

    if (zenonia_rgb565_eighth_blend_fast_path ==
        ZenoniaFontFastPathState::Unchecked) {
      zenonia_rgb565_eighth_blend_fast_path =
          zenonia_rgb565_eighth_blend_signature_matches()
              ? ZenoniaFontFastPathState::Enabled
              : ZenoniaFontFastPathState::Disabled;
      if (zenonia_rgb565_eighth_blend_fast_path ==
          ZenoniaFontFastPathState::Enabled) {
        std::fprintf(
            stderr,
            "Zenonia3 HLE: enabled native RGB565 eighth-blend loop\n");
      }
    }
    if (zenonia_rgb565_eighth_blend_fast_path !=
        ZenoniaFontFastPathState::Enabled) {
      return false;
    }
    std::uint32_t rows = regs[0];
    const std::uint32_t row_stride = regs[1];
    std::uint32_t component = regs[2];
    std::uint32_t cursor = regs[3];
    std::uint32_t row_base = regs[4];
    const std::uint32_t inner_count = regs[5];
    std::uint32_t counter = regs[9];
    std::uint64_t blended_pixels = 0;
    bool at_pixel = true;

    while (!pending_halt) {
      if (at_pixel) {
        const std::uint32_t address = cursor - 2U;
        const std::uint16_t pixel = guest_read<std::uint16_t>(address);
        regs[14] = 0xf7deU;
        component = pixel & 0xc718U;
        const std::uint32_t halved =
            static_cast<std::uint32_t>(
                static_cast<std::int32_t>(pixel & 0xf7deU) >> 1);
        const std::uint32_t result =
            halved + (component >> 3U);
        regs[12] = result;
        guest_write<std::uint16_t>(address, static_cast<std::uint16_t>(result));
        counter -= 1U;
        cursor += 2U;
        set_nzcv_after_compare(counter, 0xffffffffU);
        ++blended_pixels;
        host.AddTicks(12);
        at_pixel = counter != 0xffffffffU;
        if (at_pixel && host.GetTicksRemaining() == 0) {
          regs[15] = kPixelPc;
          break;
        }
      }

      if (!at_pixel) {
        row_base += row_stride;
        const std::uint32_t old_rows = rows;
        rows -= 1U;
        cpsr = (cpsr & 0x0fffffffU) |
               sub32(old_rows, 1U, true).nzcv;
        host.AddTicks(3);
        if (old_rows == 0) {
          regs[15] = kExitPc;
          break;
        }

        cursor = row_base;
        counter = inner_count;
        counter -= 1U;
        cursor += 2U;
        set_nzcv_after_compare(counter, 0xffffffffU);
        host.AddTicks(7);
        at_pixel = counter != 0xffffffffU;
        if (host.GetTicksRemaining() == 0) {
          regs[15] = at_pixel ? kPixelPc : kOuterTailPc;
          break;
        }
      }
    }

    regs[0] = rows;
    regs[2] = component;
    regs[3] = cursor;
    regs[4] = row_base;
    regs[9] = counter;
    ++zenonia_rgb565_eighth_blend_fast_path_calls;
    zenonia_rgb565_eighth_blend_fast_path_pixels += blended_pixels;
    if (aot_profile_enabled &&
        (zenonia_rgb565_eighth_blend_fast_path_calls == 1 ||
         (zenonia_rgb565_eighth_blend_fast_path_calls & 0x3fffU) == 0)) {
      std::fprintf(
          stderr,
          "Z3HLE eighth-blend calls=%llu pixels=%llu last_pixels=%llu pc=%08x\n",
          static_cast<unsigned long long>(
              zenonia_rgb565_eighth_blend_fast_path_calls),
          static_cast<unsigned long long>(
              zenonia_rgb565_eighth_blend_fast_path_pixels),
          static_cast<unsigned long long>(blended_pixels), regs[15]);
    }
    return true;
  }

  bool run_zenonia_rgb565_eleven_sixteenths_blend_loop() {
    constexpr std::uint32_t kPixelPc = 0x000c33aaU;
    constexpr std::uint32_t kOuterTailPc = 0x000c33e2U;
    constexpr std::uint32_t kExitPc = 0x000c3500U;
    if (regs[15] != kPixelPc || (cpsr & (1U << 5)) == 0) return false;

    if (zenonia_rgb565_eleven_sixteenths_blend_fast_path ==
        ZenoniaFontFastPathState::Unchecked) {
      zenonia_rgb565_eleven_sixteenths_blend_fast_path =
          zenonia_rgb565_eleven_sixteenths_blend_signature_matches()
              ? ZenoniaFontFastPathState::Enabled
              : ZenoniaFontFastPathState::Disabled;
      if (zenonia_rgb565_eleven_sixteenths_blend_fast_path ==
          ZenoniaFontFastPathState::Enabled) {
        std::fprintf(
            stderr,
            "Zenonia3 HLE: enabled native RGB565 "
            "eleven-sixteenths blend loop\n");
      }
    }
    if (zenonia_rgb565_eleven_sixteenths_blend_fast_path !=
        ZenoniaFontFastPathState::Enabled) {
      return false;
    }

    std::uint32_t rows = regs[0];
    const std::uint32_t row_stride = regs[1];
    std::uint32_t cursor = regs[2];
    std::uint32_t base_result = regs[3];
    std::uint32_t row_base = regs[4];
    const std::uint32_t inner_count = regs[5];
    std::uint32_t counter = regs[9];
    std::uint32_t result = regs[12];
    std::uint32_t pixel_word = regs[14];
    std::uint64_t blended_pixels = 0;
    bool at_pixel = true;

    while (!pending_halt) {
      if (at_pixel) {
        const std::uint32_t address = cursor - 2U;
        const std::uint16_t pixel = guest_read<std::uint16_t>(address);
        pixel_word = pixel;
        base_result =
            ((pixel & 0xf7deU) >> 1U) +
            ((pixel & 0xc718U) >> 3U);
        result =
            base_result + ((pixel & 0x8610U) >> 4U);
        guest_write<std::uint16_t>(address, static_cast<std::uint16_t>(result));
        counter -= 1U;
        cursor += 2U;
        set_nzcv_after_compare(counter, 0xffffffffU);
        ++blended_pixels;
        host.AddTicks(15);
        at_pixel = counter != 0xffffffffU;
        if (at_pixel && host.GetTicksRemaining() == 0) {
          regs[15] = kPixelPc;
          break;
        }
      }

      if (!at_pixel) {
        row_base += row_stride;
        const std::uint32_t old_rows = rows;
        rows -= 1U;
        cpsr = (cpsr & 0x0fffffffU) |
               sub32(old_rows, 1U, true).nzcv;
        host.AddTicks(3);
        if (old_rows == 0) {
          regs[15] = kExitPc;
          break;
        }

        cursor = row_base;
        counter = inner_count;
        counter -= 1U;
        cursor += 2U;
        set_nzcv_after_compare(counter, 0xffffffffU);
        host.AddTicks(7);
        at_pixel = counter != 0xffffffffU;
        if (host.GetTicksRemaining() == 0) {
          regs[15] = at_pixel ? kPixelPc : kOuterTailPc;
          break;
        }
      }
    }

    regs[0] = rows;
    regs[2] = cursor;
    regs[3] = base_result;
    regs[4] = row_base;
    regs[9] = counter;
    regs[12] = result;
    regs[14] = pixel_word;
    ++zenonia_rgb565_eleven_sixteenths_blend_fast_path_calls;
    zenonia_rgb565_eleven_sixteenths_blend_fast_path_pixels +=
        blended_pixels;
    if (aot_profile_enabled &&
        (zenonia_rgb565_eleven_sixteenths_blend_fast_path_calls == 1 ||
         (zenonia_rgb565_eleven_sixteenths_blend_fast_path_calls &
          0x3fffU) == 0)) {
      std::fprintf(
          stderr,
          "Z3HLE eleven-sixteenths-blend calls=%llu pixels=%llu "
          "last_pixels=%llu pc=%08x\n",
          static_cast<unsigned long long>(
              zenonia_rgb565_eleven_sixteenths_blend_fast_path_calls),
          static_cast<unsigned long long>(
              zenonia_rgb565_eleven_sixteenths_blend_fast_path_pixels),
          static_cast<unsigned long long>(blended_pixels), regs[15]);
    }
    return true;
  }

  bool run_zenonia_byte_threshold_loop() {
    constexpr std::uint32_t kPixelPc = 0x000bb66cU;
    constexpr std::uint32_t kRowTailPc = 0x000bb690U;
    constexpr std::uint32_t kExitPc = 0x000bb6a4U;
    if (regs[15] != kPixelPc || (cpsr & (1U << 5)) == 0) return false;

    if (zenonia_byte_threshold_fast_path ==
        ZenoniaFontFastPathState::Unchecked) {
      zenonia_byte_threshold_fast_path =
          zenonia_byte_threshold_signature_matches()
              ? ZenoniaFontFastPathState::Enabled
              : ZenoniaFontFastPathState::Disabled;
      if (zenonia_byte_threshold_fast_path ==
          ZenoniaFontFastPathState::Enabled) {
        std::fprintf(
            stderr,
            "Zenonia3 HLE: enabled native byte-threshold loop\n");
      }
    }
    if (zenonia_byte_threshold_fast_path !=
        ZenoniaFontFastPathState::Enabled) {
      return false;
    }

    const std::uint32_t width = regs[0];
    std::uint32_t scratch = regs[1];
    std::uint32_t destination_base = regs[2];
    std::uint32_t source_base = regs[3];
    const std::uint32_t threshold = regs[4];
    const std::uint32_t descriptor = regs[5];
    std::uint32_t row = regs[6];
    const std::uint32_t row_limit = regs[8];
    std::uint32_t source_byte = regs[9];
    std::uint32_t column = regs[12];
    std::uint32_t difference = regs[14];
    std::uint64_t processed_pixels = 0;
    bool at_pixel = true;

    while (!pending_halt) {
      if (at_pixel) {
        source_byte = guest_read<std::uint8_t>(column + source_base);
        const std::int32_t signed_source =
            static_cast<std::int8_t>(source_byte);
        difference =
            static_cast<std::uint32_t>(
                signed_source -
                static_cast<std::int32_t>(threshold));
        scratch = static_cast<std::uint32_t>(
            static_cast<std::int8_t>(
                guest_read<std::uint8_t>(column + destination_base)));
        set_nzcv_after_compare(difference, scratch);
        const bool replace =
            static_cast<std::int32_t>(difference) >
            static_cast<std::int32_t>(scratch);
        if (replace) {
          scratch = source_byte - threshold;
          guest_write<std::uint8_t>(column + destination_base,
                                     static_cast<std::uint8_t>(scratch));
        }
        column += 1U;
        set_nzcv_after_compare(width, column);
        ++processed_pixels;
        host.AddTicks(replace ? 11U : 9U);
        at_pixel =
            static_cast<std::int32_t>(width) >
            static_cast<std::int32_t>(column);
        if (at_pixel && host.GetTicksRemaining() == 0) {
          regs[15] = kPixelPc;
          break;
        }
      }

      if (!at_pixel) {
        scratch = guest_read<std::uint32_t>(descriptor + 4U);
        row += 1U;
        destination_base += scratch;
        scratch = guest_read<std::uint32_t>(descriptor + 0x14U);
        source_base += scratch;
        set_nzcv_after_compare(row_limit, row);
        host.AddTicks(7);
        if (static_cast<std::int32_t>(row_limit) <=
            static_cast<std::int32_t>(row)) {
          regs[15] = kExitPc;
          break;
        }

        column = 0;
        set_nzcv_after_compare(width, column);
        host.AddTicks(4);
        at_pixel =
            static_cast<std::int32_t>(width) >
            static_cast<std::int32_t>(column);
        if (host.GetTicksRemaining() == 0) {
          regs[15] = at_pixel ? kPixelPc : kRowTailPc;
          break;
        }
      }
    }

    regs[1] = scratch;
    regs[2] = destination_base;
    regs[3] = source_base;
    regs[6] = row;
    regs[9] = source_byte;
    regs[12] = column;
    regs[14] = difference;
    ++zenonia_byte_threshold_fast_path_calls;
    zenonia_byte_threshold_fast_path_pixels += processed_pixels;
    if (aot_profile_enabled &&
        (zenonia_byte_threshold_fast_path_calls == 1 ||
         (zenonia_byte_threshold_fast_path_calls & 0x3fffU) == 0)) {
      std::fprintf(
          stderr,
          "Z3HLE byte-threshold calls=%llu pixels=%llu "
          "last_pixels=%llu pc=%08x\n",
          static_cast<unsigned long long>(
              zenonia_byte_threshold_fast_path_calls),
          static_cast<unsigned long long>(
              zenonia_byte_threshold_fast_path_pixels),
          static_cast<unsigned long long>(processed_pixels), regs[15]);
    }
    return true;
  }

  bool run_zenonia_font_loop() {
    constexpr std::uint32_t kLoopPc = 0x000c2ac4U;
    constexpr std::uint32_t kLoopExitPc = 0x000c2a34U;
    if (regs[15] != kLoopPc || (cpsr & (1U << 5)) == 0) return false;

    if (zenonia_font_fast_path == ZenoniaFontFastPathState::Unchecked) {
      zenonia_font_fast_path = zenonia_font_loop_signature_matches()
                                   ? ZenoniaFontFastPathState::Enabled
                                   : ZenoniaFontFastPathState::Disabled;
      if (zenonia_font_fast_path == ZenoniaFontFastPathState::Enabled) {
        std::fprintf(stderr,
                     "Zenonia3 HLE: enabled native DrawEngFont pixel loop\n");
      }
    }
    if (zenonia_font_fast_path != ZenoniaFontFastPathState::Enabled) {
      return false;
    }

    std::uint32_t destination = regs[0];
    std::uint32_t source = regs[1];
    const std::uint32_t right_clip = regs[2];
    const std::uint32_t palette = regs[4];
    const std::uint32_t left_clip = regs[6];
    std::uint32_t column = regs[9];
    std::uint32_t scratch = regs[12];
    const std::uint32_t count_address = regs[13] + 2;
    std::uint16_t count = guest_read<std::uint16_t>(count_address);
    std::uint64_t copied_pixels = 0;
    bool clipped_right = false;

    while (count != 0 && !pending_halt) {
      // Match the signed GE/LT conditions in the original Thumb-2 loop.
      const bool drawable =
          static_cast<std::int32_t>(column) >=
              static_cast<std::int32_t>(left_clip) &&
          static_cast<std::int32_t>(column) <
              static_cast<std::int32_t>(right_clip);

      if (!drawable) {
        destination += 2;
        source += 1;
        column += 1;
        count = static_cast<std::uint16_t>(count - 1);
        scratch = count;
        guest_write<std::uint16_t>(count_address, count);
        // The comparison/clipping path plus its loop tail is roughly twenty
        // guest instructions. Preserve guest-time accounting while removing
        // the host-side dispatch cost.
        host.AddTicks(20);
      } else {
        // The guest uses a TBB jump into an eight-times-unrolled loop.
        unsigned chunk = count & 7U;
        if (chunk == 0) chunk = 8;
        for (unsigned i = 0; i < chunk; ++i) {
          const std::uint8_t palette_index = guest_read<std::uint8_t>(source++);
          column += 1;
          const std::uint16_t pixel =
              guest_read<std::uint16_t>(palette +
                                        std::uint32_t(palette_index) * 2);
          count = static_cast<std::uint16_t>(count - 1);
          scratch = count;
          guest_write<std::uint16_t>(destination, pixel);
          destination += 2;
          guest_write<std::uint16_t>(count_address, count);
          ++copied_pixels;
          host.AddTicks(10);

          // Each unrolled copy preserves the flags from `cmp r2, r9` and
          // clips the remainder of the run once the right edge is reached.
          if (static_cast<std::int32_t>(right_clip) <=
              static_cast<std::int32_t>(column)) {
            const std::uint16_t remainder = count;
            destination += std::uint32_t(remainder) * 2;
            source += remainder;
            count = 0;
            scratch = remainder;
            guest_write<std::uint16_t>(count_address, 0);
            clipped_right = true;
            break;
          }
          if (!(!pending_halt)) break;
        }
        // Account for the loop-entry and loop-tail instructions around the
        // unrolled pixel copies.
        host.AddTicks(18);
      }

      // A timeslice may end in the original loop. Commit an architecturally
      // valid loop-head state rather than running an unbounded native batch.
      if (host.GetTicksRemaining() == 0 && count != 0) break;
    }

    regs[0] = destination;
    regs[1] = source;
    regs[3] = count;
    regs[9] = column;
    regs[12] = scratch;
    set_nzcv_after_count_compare(count);
    regs[15] = count == 0 ? kLoopExitPc : kLoopPc;

    ++zenonia_font_fast_path_calls;
    zenonia_font_fast_path_pixels += copied_pixels;
    if (aot_profile_enabled &&
        (zenonia_font_fast_path_calls == 1 ||
         (zenonia_font_fast_path_calls & 0x3fffU) == 0)) {
      std::fprintf(
          stderr,
          "Z3HLE font calls=%llu pixels=%llu last_pixels=%llu clipped=%u\n",
          static_cast<unsigned long long>(zenonia_font_fast_path_calls),
          static_cast<unsigned long long>(zenonia_font_fast_path_pixels),
          static_cast<unsigned long long>(copied_pixels),
          clipped_right ? 1U : 0U);
    }
    return true;
  }

  CachedBlock &block_for(const A32::LocationDescriptor &loc) {
    const auto key = loc.UniqueHash();
    const std::size_t l1_index =
        ((key >> 1U) ^ (key >> 17U) ^ (key >> 33U)) &
        (kBlockL1Size - 1U);
    BlockL1Entry &l1 = block_l1[l1_index];
    if (block_l1_enabled && l1.block != nullptr && l1.key == key) {
      if (cache_profile_enabled) ++cache_l1_hits;
      return *l1.block;
    }
    if (auto it = cache.find(key); it != cache.end()) {
      if (cache_profile_enabled) ++cache_map_hits;
      if (block_l1_enabled) {
        l1.key = key;
        l1.block = it->second.get();
      }
      return *it->second;
    }

    const auto translate_start = (cache_profile_enabled || g_stall_profile)
                                     ? std::chrono::steady_clock::now()
                                     : std::chrono::steady_clock::time_point{};
    auto block = std::make_unique<IR::Block>(A32::Translate(
        loc, &host, {A32::ArchVersion::v8, false, false}));
    Opt::PolyfillPass(*block, {});
    if (std::getenv("TOUCHHLE_INTERPRETER_MINIMAL_IR") == nullptr) {
      Opt::A32GetSetElimination(*block, {.convert_nzc_to_nz = true});
      Opt::DeadCodeElimination(*block);
      Opt::A32ConstantMemoryReads(*block, &host);
      Opt::ConstantPropagation(*block);
      Opt::DeadCodeElimination(*block);
      Opt::IdentityRemovalPass(*block);
    }
    // Assign dense producer indices only after all passes have finished.
    // Operand interpretation remains on demand; this replaces only the
    // per-execution hash table used to store instruction results.
    Opt::NamingPass(*block);
    Opt::VerificationPass(*block);
    auto cached = std::make_unique<CachedBlock>(std::move(block));
    for (const IR::Inst &inst : *cached->ir) {
      PreparedInstruction prepared;
      prepared.opcode = inst.GetOpcode();
      prepared.name = inst.GetName();
      for (std::size_t i = 0; i < inst.NumArgs(); ++i) {
        // Copy the Value object verbatim. Decoding its type or payload here is
        // unsafe because produced values and metadata immediates share the
        // same IR API; execution continues to interpret it on demand.
        const IR::Value value = inst.GetArg(i);
        prepared.args[i] = value;
        const std::uint8_t bit = std::uint8_t(1U << i);
        if (value.IsEmpty()) {
          continue;
        }
        if (value.GetType() == IR::Type::A32Reg) {
          prepared.a32_register_mask |= bit;
          prepared.payloads[i] = A32::RegNumber(value.GetA32RegRef());
          continue;
        }
        if (value.GetType() == IR::Type::A32ExtReg) {
          prepared.a32_ext_register_mask |= bit;
          prepared.payloads[i] = static_cast<std::uint32_t>(value.GetA32ExtRegRef());
          continue;
        }
        // Only an immediate NZCV operand means "the current CPSR flags".
        // GetNZFromOp/GetNZCVFromOp results are also NZCV-typed, but they
        // carry computed flags and must be read from the producer.
        if ((legacy_nzcv_operands || value.IsImmediate()) &&
            value.GetType() == IR::Type::NZCVFlags) {
          prepared.nzcv_mask |= bit;
          continue;
        }
        if (!value.IsImmediate()) {
          const IR::Inst *source = value.GetInstRecursive();
          if (source) {
            prepared.result_mask |= bit;
            prepared.payloads[i] = source->GetName();
          }
          continue;
        }
        switch (value.GetType()) {
        case IR::Type::U1:
        case IR::Type::U8:
        case IR::Type::U16:
        case IR::Type::U32:
        case IR::Type::U64:
          prepared.immediate_mask |= bit;
          prepared.payloads[i] = immediate(value);
          break;
        default:
          // Register references, metadata, and Void placeholders retain the
          // raw IR::Value and are interpreted only by the opcode that owns
          // them. Never coerce them to a numeric runtime operand.
          break;
        }
      }
    cached->instructions.push_back(prepared);
  }
  cached->hook_pc = is_zenonia_hook_pc(loc.PC());
  if (!aot_entries.empty()) aot_attach(*cached, key);
  auto [it, inserted] = cache.emplace(key, std::move(cached));
    (void)inserted;
    if (g_stall_profile) {
      ++g_stall_translate_blocks;
      g_stall_translate_ns += static_cast<std::uint64_t>(
          std::chrono::duration_cast<std::chrono::nanoseconds>(
              std::chrono::steady_clock::now() - translate_start)
              .count());
    }
    if (cache_profile_enabled) {
      ++cache_misses;
      const auto translate_ns =
          std::chrono::duration_cast<std::chrono::nanoseconds>(
              std::chrono::steady_clock::now() - translate_start)
              .count();
      cache_translate_ns += static_cast<std::uint64_t>(translate_ns);
      cache_translate_max_ns =
          std::max(cache_translate_max_ns,
                   static_cast<std::uint64_t>(translate_ns));
      if (cache.bucket_count() != cache_bucket_count) {
        ++cache_rehashes;
        cache_bucket_count = cache.bucket_count();
      }
      if (cache_misses == 1 || (cache_misses & 0xffU) == 0) {
        std::fprintf(
            stderr,
            "Portable cache: blocks=%llu l1_hits=%llu map_hits=%llu "
            "translate_mean_us=%.2f translate_max_us=%.2f rehashes=%llu "
            "direct_links=%llu/%llu\n",
            static_cast<unsigned long long>(cache_misses),
            static_cast<unsigned long long>(cache_l1_hits),
            static_cast<unsigned long long>(cache_map_hits),
            static_cast<double>(cache_translate_ns) /
                static_cast<double>(cache_misses) / 1000.0,
            static_cast<double>(cache_translate_max_ns) / 1000.0,
            static_cast<unsigned long long>(cache_rehashes),
            static_cast<unsigned long long>(direct_link_hits),
            static_cast<unsigned long long>(direct_link_resolves));
      }
    }
    if (block_l1_enabled) {
      l1.key = key;
      l1.block = it->second.get();
    }
    return *it->second;
  }

  static std::uint64_t lo64(u128 value) { return static_cast<std::uint64_t>(value); }
  static std::uint32_t lo32(u128 value) { return static_cast<std::uint32_t>(value); }

  u128 immediate(const IR::Value &value) const {
    switch (value.GetType()) {
    case IR::Type::U1: return value.GetU1();
    case IR::Type::U8: return value.GetU8();
    case IR::Type::U16: return value.GetU16();
    case IR::Type::U32: return value.GetU32();
    case IR::Type::U64: return value.GetU64();
    case IR::Type::NZCVFlags: return cpsr & 0xf0000000U;
    default:
      std::fprintf(stderr, "portable interpreter: unsupported immediate type %s\n",
                   IR::GetNameOf(value.GetType()).c_str());
      return 0;
    }
  }

  Result result_for(
      const IR::Value &value,
      const std::vector<Result> &values) const {
    if (value.IsEmpty()) return {};
    if (value.IsImmediate()) {
      switch (value.GetType()) {
      case IR::Type::U1:
      case IR::Type::U8:
      case IR::Type::U16:
      case IR::Type::U32:
      case IR::Type::U64:
        return Result{immediate(value)};
      case IR::Type::NZCVFlags:
        return Result{cpsr & 0xf0000000U, cpsr & 0xf0000000U, false, false, true};
      default:
        return {};
      }
    }
    const IR::Inst *source = value.GetInstRecursive();
    if (!source) return {};
    const unsigned name = source->GetName();
    if (name < values.size()) return values[name];
    std::fprintf(stderr, "portable interpreter: missing IR value\n");
    return {};
  }

  __attribute__((always_inline)) inline Result prepared_result(
      const PreparedInstruction &inst, unsigned index,
      const std::vector<Result> &values) const {
    const std::uint8_t bit = std::uint8_t(1U << index);
    if (inst.immediate_mask & bit) return Result{inst.payloads[index]};
    if (inst.nzcv_mask & bit) return Result{cpsr & 0xf0000000U};
    if (inst.result_mask & bit) {
      const unsigned name = static_cast<unsigned>(inst.payloads[index]);
      if (name < values.size()) return values[name];
    }
    return result_for(inst.args[index], values);
  }

  __attribute__((always_inline)) inline std::uint64_t arg64(
      const PreparedInstruction &inst, unsigned index,
      const std::vector<Result> &values) const {
    return lo64(prepared_result(inst, index, values).value);
  }

  __attribute__((always_inline)) inline u128 arg128(
      const PreparedInstruction &inst, unsigned index,
      const std::vector<Result> &values) const {
    return prepared_result(inst, index, values).value;
  }

  __attribute__((always_inline)) inline Result
  add32(std::uint32_t a, std::uint32_t b, bool carry) const {
    const std::uint64_t wide = std::uint64_t(a) + b + (carry ? 1 : 0);
    const std::uint32_t out = static_cast<std::uint32_t>(wide);
    const bool overflow = (~(a ^ b) & (a ^ out) & 0x80000000U) != 0;
    return Result{out, nz_flags(out, 32) | (wide >> 32 ? 0x20000000U : 0U) |
                           (overflow ? 0x10000000U : 0U),
                  bool(wide >> 32), overflow, true};
  }

  __attribute__((always_inline)) inline Result
  sub32(std::uint32_t a, std::uint32_t b, bool carry) const {
    const std::uint64_t wide = std::uint64_t(a) + std::uint64_t(~b) + (carry ? 1 : 0);
    const std::uint32_t out = static_cast<std::uint32_t>(wide);
    const bool overflow = ((a ^ b) & (a ^ out) & 0x80000000U) != 0;
    return Result{out, nz_flags(out, 32) | (wide >> 32 ? 0x20000000U : 0U) |
                           (overflow ? 0x10000000U : 0U),
                  bool(wide >> 32), overflow, true};
  }

  __attribute__((always_inline)) inline Result
  shift32(IR::Opcode op, std::uint32_t value, unsigned shift,
          bool carry_in) const {
    Result out;
    if (op == IR::Opcode::LogicalShiftLeft32) {
      if (shift == 0) { out.value = value; out.carry = carry_in; }
      else if (shift < 32) { out.value = value << shift; out.carry = (value >> (32 - shift)) & 1; }
      else if (shift == 32) { out.value = 0; out.carry = value & 1; }
      else { out.value = 0; out.carry = false; }
    } else if (op == IR::Opcode::LogicalShiftRight32) {
      if (shift == 0) { out.value = value; out.carry = carry_in; }
      else if (shift < 32) { out.value = value >> shift; out.carry = (value >> (shift - 1)) & 1; }
      else if (shift == 32) { out.value = 0; out.carry = value >> 31; }
      else { out.value = 0; out.carry = false; }
    } else if (op == IR::Opcode::ArithmeticShiftRight32) {
      if (shift == 0) { out.value = value; out.carry = carry_in; }
      else if (shift < 32) { out.value = std::uint32_t(std::int32_t(value) >> shift); out.carry = (value >> (shift - 1)) & 1; }
      else { out.value = (value & 0x80000000U) ? 0xffffffffU : 0; out.carry = value >> 31; }
    } else {
      if (shift == 0) { out.value = value; out.carry = carry_in; }
      else {
        shift &= 31;
        if (shift == 0) { out.value = value; out.carry = value >> 31; }
        else { out.value = (value >> shift) | (value << (32 - shift)); out.carry = (value >> (shift - 1)) & 1; }
      }
    }
    out.nzcv = nz_flags(lo32(out.value), 32) | (out.carry ? 0x20000000U : 0U);
    out.has_nzcv = true;
    return out;
  }

  std::uint64_t get_ext64(A32::ExtReg reg) const {
    const size_t n = A32::RegNumber(reg);
    return std::uint64_t(extregs[n * 2]) | (std::uint64_t(extregs[n * 2 + 1]) << 32);
  }

  void set_ext64(A32::ExtReg reg, std::uint64_t value) {
    const size_t n = A32::RegNumber(reg);
    extregs[n * 2] = static_cast<std::uint32_t>(value);
    extregs[n * 2 + 1] = static_cast<std::uint32_t>(value >> 32);
  }

  u128 get_vector(A32::ExtReg reg) const {
    if (A32::IsDoubleExtReg(reg)) return get_ext64(reg);
    const size_t q = A32::RegNumber(reg);
    const size_t base = q * 4;
    return u128(extregs[base]) | (u128(extregs[base + 1]) << 32) |
           (u128(extregs[base + 2]) << 64) | (u128(extregs[base + 3]) << 96);
  }

  void set_vector(A32::ExtReg reg, u128 value) {
    if (A32::IsDoubleExtReg(reg)) { set_ext64(reg, lo64(value)); return; }
    const size_t base = A32::RegNumber(reg) * 4;
    for (size_t i = 0; i < 4; ++i) extregs[base + i] = static_cast<std::uint32_t>(value >> (i * 32));
  }

  __attribute__((always_inline)) inline Result
  execute(const PreparedInstruction &inst,
          std::vector<Result> &values,
          IR::LocationDescriptor end_location) {
    using O = IR::Opcode;
    Result out;
    const auto a32reg = [&](unsigned i) __attribute__((always_inline)) {
      const std::uint8_t bit = std::uint8_t(1U << i);
      return inst.a32_register_mask & bit
                 ? static_cast<std::size_t>(inst.payloads[i])
                 : A32::RegNumber(inst.args[i].GetA32RegRef());
    };
    const auto extreg = [&](unsigned i) __attribute__((always_inline)) {
      const std::uint8_t bit = std::uint8_t(1U << i);
      return inst.a32_ext_register_mask & bit
                 ? static_cast<A32::ExtReg>(
                       static_cast<std::uint32_t>(inst.payloads[i]))
                 : inst.args[i].GetA32ExtRegRef();
    };
    const auto a = [&](unsigned i) __attribute__((always_inline)) {
      return arg64(inst, i, values);
    };

    switch (inst.opcode) {
    case O::PushRSB: break;
    case O::A32SetCheckBit: check_bit = a(0) != 0; break;
    case O::A32GetRegister: out.value = regs[a32reg(0)]; break;
    case O::A32SetRegister: regs[a32reg(0)] = static_cast<std::uint32_t>(a(1)); break;
    case O::A32GetExtendedRegister32: out.value = extregs[A32::RegNumber(extreg(0))]; break;
    case O::A32SetExtendedRegister32: extregs[A32::RegNumber(extreg(0))] = static_cast<std::uint32_t>(a(1)); break;
    case O::A32GetExtendedRegister64: out.value = get_ext64(extreg(0)); break;
    case O::A32SetExtendedRegister64: set_ext64(extreg(0), a(1)); break;
    case O::A32GetVector: out.value = get_vector(extreg(0)); break;
    case O::A32SetVector: set_vector(extreg(0), arg128(inst, 1, values)); break;
    case O::A32GetCFlag: out.value = (cpsr >> 29) & 1; break;
    case O::A32GetFpscrNZCV: out.value = fpscr & 0xf0000000U; break;
    case O::A32SetFpscrNZCV: fpscr = (fpscr & 0x0fffffffU) | (std::uint32_t(a(0)) & 0xf0000000U); break;
    case O::A32SetCpsrNZCV:
    case O::A32SetCpsrNZCVRaw: cpsr = (cpsr & 0x0fffffffU) | (std::uint32_t(a(0)) & 0xf0000000U); break;
    case O::A32SetCpsrNZ: cpsr = (cpsr & 0x3fffffffU) | (std::uint32_t(a(0)) & 0xc0000000U); break;
    case O::A32SetCpsrNZC: cpsr = (cpsr & 0x1fffffffU) | (std::uint32_t(a(0)) & 0xc0000000U) | (a(1) ? 0x20000000U : 0); break;
    case O::A32BXWritePC: {
      const std::uint32_t target = static_cast<std::uint32_t>(a(0));
      const bool thumb = target & 1;
      regs[15] = target & (thumb ? ~1U : ~3U);
      cpsr = (cpsr & ~(1U << 5)) | (thumb ? 1U << 5 : 0);
      break;
    }
    case O::A32UpdateUpperLocationDescriptor: {
      const A32::LocationDescriptor end{end_location};
      cpsr = (cpsr & ~A32::LocationDescriptor::CPSR_MODE_MASK) |
             (end.CPSR().Value() & A32::LocationDescriptor::CPSR_MODE_MASK);
      fpscr = (fpscr & ~A32::LocationDescriptor::FPSCR_MODE_MASK) |
              (end.FPSCR().Value() & A32::LocationDescriptor::FPSCR_MODE_MASK);
      break;
    }
    case O::A32CallSupervisor: host.CallSVC(static_cast<std::uint32_t>(a(0))); break;
    case O::GetCarryFromOp: out.value = prepared_result(inst, 0, values).carry; break;
    case O::GetOverflowFromOp: out.value = prepared_result(inst, 0, values).overflow; break;
    case O::GetNZCVFromOp: {
      const Result parent = prepared_result(inst, 0, values);
      out.value = parent.has_nzcv ? parent.nzcv : nz_flags(lo64(parent.value), inst.args[0].GetType() == IR::Type::U64 ? 64 : 32);
      break;
    }
    case O::GetNZFromOp: {
      const Result parent = prepared_result(inst, 0, values);
      out.value = nz_flags(lo64(parent.value), inst.args[0].GetType() == IR::Type::U64 ? 64 : 32);
      break;
    }
    case O::GetCFlagFromNZCV: out.value = (a(0) >> 29) & 1; break;
    case O::Pack2x32To1x64: out.value = std::uint64_t(std::uint32_t(a(0))) | (std::uint64_t(std::uint32_t(a(1))) << 32); break;
    case O::LeastSignificantWord: out.value = std::uint32_t(a(0)); break;
    case O::LeastSignificantHalf: out.value = std::uint16_t(a(0)); break;
    case O::LeastSignificantByte: out.value = std::uint8_t(a(0)); break;
    case O::MostSignificantWord: out.value = a(0) >> 32; out.carry = (a(0) >> 31) & 1; break;
    case O::IsZero32: out.value = std::uint32_t(a(0)) == 0; break;
    case O::LogicalShiftLeft32:
    case O::LogicalShiftRight32:
    case O::ArithmeticShiftRight32:
    case O::RotateRight32: out = shift32(inst.opcode, std::uint32_t(a(0)), unsigned(a(1)) & 0xff, a(2) != 0); break;
    case O::Add32: out = add32(std::uint32_t(a(0)), std::uint32_t(a(1)), a(2) != 0); break;
    case O::Sub32: out = sub32(std::uint32_t(a(0)), std::uint32_t(a(1)), a(2) != 0); break;
    case O::Mul32: out.value = std::uint32_t(a(0)) * std::uint32_t(a(1)); break;
    case O::Mul64: out.value = std::uint64_t(a(0)) * std::uint64_t(a(1)); break;
    case O::And32: out.value = std::uint32_t(a(0)) & std::uint32_t(a(1)); break;
    case O::AndNot32: out.value = std::uint32_t(a(0)) & ~std::uint32_t(a(1)); break;
    case O::Eor32: out.value = std::uint32_t(a(0)) ^ std::uint32_t(a(1)); break;
    case O::Or32: out.value = std::uint32_t(a(0)) | std::uint32_t(a(1)); break;
    case O::Not32: out.value = ~std::uint32_t(a(0)); break;
    case O::SignExtendByteToWord: out.value = std::uint32_t(std::int32_t(std::int8_t(a(0)))); break;
    case O::SignExtendHalfToWord: out.value = std::uint32_t(std::int32_t(std::int16_t(a(0)))); break;
    case O::SignExtendWordToLong: out.value = std::uint64_t(std::int64_t(std::int32_t(a(0)))); break;
    case O::ZeroExtendByteToWord: out.value = std::uint8_t(a(0)); break;
    case O::ZeroExtendHalfToWord: out.value = std::uint16_t(a(0)); break;
    case O::ZeroExtendWordToLong: out.value = std::uint32_t(a(0)); break;
    case O::ByteReverseHalf: {
      const std::uint16_t value = std::uint16_t(a(0));
      out.value = std::uint16_t((value >> 8) | (value << 8));
      break;
    }
    case O::CountLeadingZeros32: out.value = a(0) ? __builtin_clz(std::uint32_t(a(0))) : 32; break;
    case O::A32ReadMemory8: out.value = host.MemoryRead8(std::uint32_t(a(1))); break;
    case O::A32ReadMemory16: out.value = host.MemoryRead16(std::uint32_t(a(1))); break;
    case O::A32ReadMemory32: out.value = host.MemoryRead32(std::uint32_t(a(1))); break;
    case O::A32WriteMemory8: host.MemoryWrite8(std::uint32_t(a(1)), std::uint8_t(a(2))); break;
    case O::A32WriteMemory16: host.MemoryWrite16(std::uint32_t(a(1)), std::uint16_t(a(2))); break;
    case O::A32WriteMemory32: host.MemoryWrite32(std::uint32_t(a(1)), std::uint32_t(a(2))); break;
    case O::FPAdd64:
    case O::FPSub64:
    case O::FPMul64:
    case O::FPDiv64: {
      const double x = bit_copy<double>(std::uint64_t(a(0)));
      const double y = bit_copy<double>(std::uint64_t(a(1)));
      double z = 0;
      if (inst.opcode == O::FPAdd64) z = x + y;
      else if (inst.opcode == O::FPSub64) z = x - y;
      else if (inst.opcode == O::FPMul64) z = x * y;
      else z = x / y;
      out.value = bit_copy<std::uint64_t>(z);
      break;
    }
    case O::FPCompare64: {
      const double x = bit_copy<double>(std::uint64_t(a(0)));
      const double y = bit_copy<double>(std::uint64_t(a(1)));
      if (std::isnan(x) || std::isnan(y)) out.value = 0x30000000U;
      else if (x == y) out.value = 0x60000000U;
      else if (x < y) out.value = 0x80000000U;
      else out.value = 0x20000000U;
      break;
    }
    case O::FPCompare32: {
      const float x = bit_copy<float>(std::uint32_t(a(0)));
      const float y = bit_copy<float>(std::uint32_t(a(1)));
      if (std::isnan(x) || std::isnan(y)) out.value = 0x30000000U;
      else if (x == y) out.value = 0x60000000U;
      else if (x < y) out.value = 0x80000000U;
      else out.value = 0x20000000U;
      break;
    }
    case O::FPDiv32: {
      const float x = bit_copy<float>(std::uint32_t(a(0)));
      const float y = bit_copy<float>(std::uint32_t(a(1)));
      out.value = bit_copy<std::uint32_t>(x / y);
      break;
    }
    case O::FPDoubleToSingle: {
      const float z = static_cast<float>(bit_copy<double>(std::uint64_t(a(0))));
      out.value = bit_copy<std::uint32_t>(z);
      break;
    }
    case O::FPDoubleToFixedS32:
    case O::FPSingleToFixedS32: {
      const double x = inst.opcode == O::FPDoubleToFixedS32
                           ? bit_copy<double>(std::uint64_t(a(0)))
                           : double(bit_copy<float>(std::uint32_t(a(0))));
      const double scaled = std::ldexp(x, int(a(1)));
      const double r = rounded(scaled, std::uint8_t(a(2)));
      const auto clamped = std::clamp(r, double(std::numeric_limits<std::int32_t>::min()), double(std::numeric_limits<std::int32_t>::max()));
      out.value = std::uint32_t(std::int32_t(clamped));
      break;
    }
    case O::FPFixedS32ToSingle:
    case O::FPFixedS32ToDouble: {
      const double d = std::ldexp(double(std::int32_t(a(0))), -int(a(1)));
      if (inst.opcode == O::FPFixedS32ToSingle) {
        const float f = static_cast<float>(d);
        out.value = bit_copy<std::uint32_t>(f);
      } else out.value = bit_copy<std::uint64_t>(d);
      break;
    }
    case O::VectorAnd:
      out.value = arg128(inst, 0, values) & arg128(inst, 1, values);
      break;
    case O::VectorAndNot:
      out.value = arg128(inst, 0, values) & ~arg128(inst, 1, values);
      break;
    case O::VectorEor:
      out.value = arg128(inst, 0, values) ^ arg128(inst, 1, values);
      break;
    case O::VectorNot:
      out.value = ~arg128(inst, 0, values);
      break;
    case O::VectorOr:
      out.value = arg128(inst, 0, values) | arg128(inst, 1, values);
      break;
    case O::VectorZeroUpper: out.value = std::uint64_t(arg128(inst, 0, values)); break;
    case O::FPVectorAdd32:
    case O::FPVectorSub32:
    case O::FPVectorMul32: {
      const u128 x = arg128(inst, 0, values), y = arg128(inst, 1, values);
      u128 z = 0;
      for (unsigned lane = 0; lane < 4; ++lane) {
        const float xf = bit_copy<float>(std::uint32_t(x >> (lane * 32)));
        const float yf = bit_copy<float>(std::uint32_t(y >> (lane * 32)));
        const float rf = inst.opcode == O::FPVectorAdd32
                             ? xf + yf
                             : inst.opcode == O::FPVectorSub32 ? xf - yf : xf * yf;
        z |= u128(bit_copy<std::uint32_t>(rf)) << (lane * 32);
      }
      out.value = z;
      break;
    }
    default:
      std::fprintf(stderr, "portable interpreter: unsupported opcode %s at %08x\n",
                   IR::GetNameOf(inst.opcode).c_str(), regs[15]);
      host.ExceptionRaised(regs[15], A32::Exception::UndefinedInstruction);
      break;
    }
    return out;
  }

  __attribute__((always_inline)) inline void execute_native_reg_arith_store(
      CachedBlock &block, std::size_t index) {
    const PreparedInstruction &load = block.instructions[index];
    const PreparedInstruction &arithmetic = block.instructions[index + 1];
    const PreparedInstruction &store = block.instructions[index + 2];
    const std::size_t source_register =
        static_cast<std::size_t>(load.payloads[0]);
    block.values[load.name].value = regs[source_register];

    const std::uint32_t left =
        static_cast<std::uint32_t>(arg64(arithmetic, 0, block.values));
    const std::uint32_t right =
        static_cast<std::uint32_t>(arg64(arithmetic, 1, block.values));
    const bool carry = arg64(arithmetic, 2, block.values) != 0;
    Result result = arithmetic.opcode == IR::Opcode::Add32
                        ? add32(left, right, carry)
                        : sub32(left, right, carry);
    block.values[arithmetic.name] = result;

    const std::size_t destination_register =
        static_cast<std::size_t>(store.payloads[0]);
    regs[destination_register] = static_cast<std::uint32_t>(result.value);
    block.values[store.name] = {};
  }

  __attribute__((always_inline)) inline void execute_native_arith_store(
      CachedBlock &block, std::size_t index) {
    const PreparedInstruction &arithmetic = block.instructions[index];
    const PreparedInstruction &store = block.instructions[index + 1];
    const std::uint32_t left =
        static_cast<std::uint32_t>(arg64(arithmetic, 0, block.values));
    const std::uint32_t right =
        static_cast<std::uint32_t>(arg64(arithmetic, 1, block.values));
    const bool carry = arg64(arithmetic, 2, block.values) != 0;
    Result result = arithmetic.opcode == IR::Opcode::Add32
                        ? add32(left, right, carry)
                        : sub32(left, right, carry);
    block.values[arithmetic.name] = result;

    const std::size_t destination_register =
        static_cast<std::size_t>(store.payloads[0]);
    regs[destination_register] = static_cast<std::uint32_t>(result.value);
    block.values[store.name] = {};
  }

  __attribute__((always_inline)) inline Result
  execute_native_zero_extend(const PreparedInstruction &extend,
                             const Result &loaded) {
    Result result;
    switch (extend.opcode) {
    case IR::Opcode::ZeroExtendByteToWord:
    case IR::Opcode::ZeroExtendHalfToWord:
    case IR::Opcode::ZeroExtendWordToLong:
      result.value = loaded.value;
      break;
    default:
      __builtin_unreachable();
    }
    return result;
  }

  __attribute__((always_inline)) inline Result
  execute_native_memory_read(const PreparedInstruction &load,
                             std::uint32_t address) {
    Result loaded;
    switch (load.opcode) {
    case IR::Opcode::A32ReadMemory8:
      loaded.value = host.MemoryRead8(address);
      break;
    case IR::Opcode::A32ReadMemory16:
      loaded.value = host.MemoryRead16(address);
      break;
    case IR::Opcode::A32ReadMemory32:
      loaded.value = host.MemoryRead32(address);
      break;
    default:
      __builtin_unreachable();
    }
    return loaded;
  }

  __attribute__((always_inline)) inline void
  execute_native_arith_memory_load_extend(CachedBlock &block,
                                           std::size_t index,
                                           bool register_prefix,
                                           bool store_result) {
    const std::size_t arithmetic_index = index + (register_prefix ? 1 : 0);
    if (register_prefix) {
      const PreparedInstruction &get_register = block.instructions[index];
      const std::size_t source_register =
          static_cast<std::size_t>(get_register.payloads[0]);
      block.values[get_register.name].value = regs[source_register];
    }

    const PreparedInstruction &arithmetic =
        block.instructions[arithmetic_index];
    const PreparedInstruction &load =
        block.instructions[arithmetic_index + 1];
    const PreparedInstruction &extend =
        block.instructions[arithmetic_index + 2];
    const std::uint32_t left =
        static_cast<std::uint32_t>(arg64(arithmetic, 0, block.values));
    const std::uint32_t right =
        static_cast<std::uint32_t>(arg64(arithmetic, 1, block.values));
    const bool carry = arg64(arithmetic, 2, block.values) != 0;
    const Result arithmetic_result =
        arithmetic.opcode == IR::Opcode::Add32
            ? add32(left, right, carry)
            : sub32(left, right, carry);
    block.values[arithmetic.name] = arithmetic_result;

    const std::uint32_t address =
        static_cast<std::uint32_t>(arg64(load, 1, block.values));
    const Result loaded = execute_native_memory_read(load, address);
    block.values[load.name] = loaded;
    const Result extended = execute_native_zero_extend(extend, loaded);
    block.values[extend.name] = extended;

    if (store_result) {
      const PreparedInstruction &store =
          block.instructions[arithmetic_index + 3];
      const std::size_t destination_register =
          static_cast<std::size_t>(store.payloads[0]);
      regs[destination_register] = static_cast<std::uint32_t>(extended.value);
      block.values[store.name] = {};
    }
  }

  __attribute__((always_inline)) inline void
  execute_native_memory_load_extend(CachedBlock &block, std::size_t index,
                                     bool store_result) {
    const PreparedInstruction &load = block.instructions[index];
    const PreparedInstruction &extend = block.instructions[index + 1];
    const std::uint32_t address =
        static_cast<std::uint32_t>(arg64(load, 1, block.values));
    const Result loaded = execute_native_memory_read(load, address);
    block.values[load.name] = loaded;
    const Result extended = execute_native_zero_extend(extend, loaded);
    block.values[extend.name] = extended;

    if (store_result) {
      const PreparedInstruction &store = block.instructions[index + 2];
      const std::size_t destination_register =
          static_cast<std::size_t>(store.payloads[0]);
      regs[destination_register] = static_cast<std::uint32_t>(extended.value);
      block.values[store.name] = {};
    }
  }

  __attribute__((always_inline)) inline void
  execute_native_arith_memory_load_store(CachedBlock &block,
                                          std::size_t index,
                                          bool register_prefix) {
    const std::size_t arithmetic_index = index + (register_prefix ? 1 : 0);
    if (register_prefix) {
      const PreparedInstruction &load = block.instructions[index];
      const std::size_t source_register =
          static_cast<std::size_t>(load.payloads[0]);
      block.values[load.name].value = regs[source_register];
    }

    const PreparedInstruction &arithmetic =
        block.instructions[arithmetic_index];
    const PreparedInstruction &load =
        block.instructions[arithmetic_index + 1];
    const PreparedInstruction &store =
        block.instructions[arithmetic_index + 2];
    const std::uint32_t left =
        static_cast<std::uint32_t>(arg64(arithmetic, 0, block.values));
    const std::uint32_t right =
        static_cast<std::uint32_t>(arg64(arithmetic, 1, block.values));
    const bool carry = arg64(arithmetic, 2, block.values) != 0;
    const Result arithmetic_result =
        arithmetic.opcode == IR::Opcode::Add32
            ? add32(left, right, carry)
            : sub32(left, right, carry);
    block.values[arithmetic.name] = arithmetic_result;

    Result loaded;
    const std::uint32_t address =
        static_cast<std::uint32_t>(arg64(load, 1, block.values));
    switch (load.opcode) {
    case IR::Opcode::A32ReadMemory8:
      loaded.value = host.MemoryRead8(address);
      break;
    case IR::Opcode::A32ReadMemory16:
      loaded.value = host.MemoryRead16(address);
      break;
    case IR::Opcode::A32ReadMemory32:
      loaded.value = host.MemoryRead32(address);
      break;
    default:
      __builtin_unreachable();
    }
    block.values[load.name] = loaded;

    const std::size_t destination_register =
        static_cast<std::size_t>(store.payloads[0]);
    regs[destination_register] = static_cast<std::uint32_t>(loaded.value);
    block.values[store.name] = {};
  }

  __attribute__((always_inline)) inline void
  execute_native_memory_load_store(CachedBlock &block, std::size_t index) {
    const PreparedInstruction &load = block.instructions[index];
    const PreparedInstruction &store = block.instructions[index + 1];
    const std::uint32_t address =
        static_cast<std::uint32_t>(arg64(load, 1, block.values));
    Result loaded;
    switch (load.opcode) {
    case IR::Opcode::A32ReadMemory8:
      loaded.value = host.MemoryRead8(address);
      break;
    case IR::Opcode::A32ReadMemory16:
      loaded.value = host.MemoryRead16(address);
      break;
    case IR::Opcode::A32ReadMemory32:
      loaded.value = host.MemoryRead32(address);
      break;
    default:
      __builtin_unreachable();
    }
    block.values[load.name] = loaded;

    const std::size_t destination_register =
        static_cast<std::size_t>(store.payloads[0]);
    regs[destination_register] = static_cast<std::uint32_t>(loaded.value);
    block.values[store.name] = {};
  }

  __attribute__((always_inline)) inline void execute_native_nzcv_store(
      CachedBlock &block, std::size_t index) {
    const PreparedInstruction &get_nzcv = block.instructions[index];
    const PreparedInstruction &set_nzcv = block.instructions[index + 1];
    const Result parent =
        prepared_result(get_nzcv, 0, block.values);
    const std::uint32_t nzcv =
        parent.has_nzcv
            ? parent.nzcv
            : nz_flags(lo64(parent.value),
                       get_nzcv.args[0].GetType() == IR::Type::U64 ? 64
                                                                  : 32);
    block.values[get_nzcv.name].value = nzcv;
    cpsr = (cpsr & 0x0fffffffU) | (nzcv & 0xf0000000U);
    block.values[set_nzcv.name] = {};
  }

  bool execute_native_block(CachedBlock &block) {
    for (std::size_t i = 0; i < block.instructions.size();) {
      // A dense switch lets the compiler emit a single indirect jump instead
      // of walking a chain of equality tests on the hottest loop in the
      // interpreter. Span kinds and their instruction strides must stay in
      // sync with the span builder above.
      switch (block.native_spans[i]) {
        case kNativeRegArithmeticMemoryLoadExtendStore:
          execute_native_arith_memory_load_extend(block, i, true, true);
          ++native_span_hits;
          native_instructions += 5;
          i += 5;
          break;
        case kNativeArithmeticMemoryLoadExtendStore:
          execute_native_arith_memory_load_extend(block, i, false, true);
          ++native_span_hits;
          native_instructions += 4;
          i += 4;
          break;
        case kNativeMemoryLoadExtendStore:
          execute_native_memory_load_extend(block, i, true);
          ++native_span_hits;
          native_instructions += 3;
          i += 3;
          break;
        case kNativeRegArithmeticMemoryLoadExtend:
          execute_native_arith_memory_load_extend(block, i, true, false);
          ++native_span_hits;
          native_instructions += 4;
          i += 4;
          break;
        case kNativeArithmeticMemoryLoadExtend:
          execute_native_arith_memory_load_extend(block, i, false, false);
          ++native_span_hits;
          native_instructions += 3;
          i += 3;
          break;
        case kNativeMemoryLoadExtend:
          execute_native_memory_load_extend(block, i, false);
          ++native_span_hits;
          native_instructions += 2;
          i += 2;
          break;
        case kNativeRegArithmeticMemoryLoadStore:
          execute_native_arith_memory_load_store(block, i, true);
          ++native_span_hits;
          native_instructions += 4;
          i += 4;
          break;
        case kNativeArithmeticMemoryLoadStore:
          execute_native_arith_memory_load_store(block, i, false);
          ++native_span_hits;
          native_instructions += 3;
          i += 3;
          break;
        case kNativeMemoryLoadStore:
          execute_native_memory_load_store(block, i);
          ++native_span_hits;
          native_instructions += 2;
          i += 2;
          break;
        case kNativeRegArithmeticStore:
          execute_native_reg_arith_store(block, i);
          ++native_span_hits;
          native_instructions += 3;
          i += 3;
          break;
        case kNativeArithmeticStore:
          execute_native_arith_store(block, i);
          ++native_span_hits;
          native_instructions += 2;
          i += 2;
          break;
        case kNativeNzcvStore:
          execute_native_nzcv_store(block, i);
          ++native_span_hits;
          native_instructions += 2;
          i += 2;
          break;
        default: {
          const PreparedInstruction &instruction = block.instructions[i++];
          block.values[instruction.name] =
              execute(instruction, block.values, block.end_location);
          break;
        }
      }
      if (!(!pending_halt)) return false;
    }
    return true;
  }

  bool apply_terminal(const IR::Terminal &terminal) {
    if (const auto *link = boost::get<IR::Term::LinkBlock>(&terminal)) { set_location(link->next); return true; }
    if (const auto *link = boost::get<IR::Term::LinkBlockFast>(&terminal)) { set_location(link->next); return true; }
    if (boost::get<IR::Term::ReturnToDispatch>(&terminal) ||
        boost::get<IR::Term::PopRSBHint>(&terminal) ||
        boost::get<IR::Term::FastDispatchHint>(&terminal)) return true;
    if (const auto *branch = boost::get<IR::Term::If>(&terminal))
      return apply_terminal(condition_passed(branch->if_, cpsr) ? branch->then_ : branch->else_);
    if (const auto *branch = boost::get<IR::Term::CheckBit>(&terminal))
      return apply_terminal(check_bit ? branch->then_ : branch->else_);
    if (const auto *check = boost::get<IR::Term::CheckHalt>(&terminal))
      return !pending_halt && apply_terminal(check->else_);
    if (const auto *interpret = boost::get<IR::Term::Interpret>(&terminal)) {
      host.InterpreterFallback(A32::LocationDescriptor{interpret->next}.PC(), interpret->num_instructions);
      return false;
    }
    std::fprintf(stderr, "portable interpreter: invalid terminal\n");
    host.ExceptionRaised(regs[15], A32::Exception::UndefinedInstruction);
    return false;
  }

#include "portable_aot.inc"

  Dynarmic::HaltReason run(bool single_step) {
    host.clear_pending_halt_reason();
    std::size_t blocks_executed = 0;
    CachedBlock *direct_target_block = nullptr;
    for (;;) {
      const A32::LocationDescriptor location = descriptor(single_step);
      // A game-specific fast path may consume this location before the normal
      // block dispatcher. Discard the predecessor's candidate up front so it
      // can never be reused after such a fast path changes the guest PC.
      CachedBlock *const linked_candidate = direct_target_block;
      direct_target_block = nullptr;
      if (dispatch_zenonia_hook(location.PC(), single_step)) {
        if (!(!pending_halt)) return pending_halt;
        if (host.GetTicksRemaining() == 0)
          return static_cast<Dynarmic::HaltReason>(0);
        continue;
      }
      if (sampled_profile_enabled && !sampled_profile_reported) {
        maybe_activate_sampled_profile();
        if (sampled_profile_active) {
          ++sampled_profile_blocks;
          if ((sampled_profile_blocks & sampled_profile_mask) == 0) {
            ++block_counts[location.UniqueHash()];
            if (++sampled_profile_samples >= sampled_profile_target) {
              sampled_profile_reported = true;
              report_sampled_hot_blocks();
            }
          }
        }
      }
      CachedBlock &cached =
          linked_candidate != nullptr ? *linked_candidate
                                      : block_for(location);
      if (aot_chain_enabled && cached.aot_fn != nullptr && !single_step &&
          cached.condition == IR::Cond::AL) {
        Dynarmic::HaltReason halt{};
        if (run_aot_chain(&cached, direct_target_block, halt)) return halt;
        continue;
      }
      if (aot_profile_enabled) {
        ++cached.execution_count;
        if (++profiled_blocks == next_profile_report) {
          if (aot_emit_path.empty()) report_hot_blocks();
          else aot_emit_source();
          next_profile_report += 1U << 26;
        }
      }
      if (cache_profile_enabled && linked_candidate != nullptr) {
        ++direct_link_hits;
      }
      if (opcode_profile_enabled && !opcode_profile_reported &&
          ((++opcode_profile_blocks & 0x3ffU) == 0)) {
        for (const PreparedInstruction &inst : cached.instructions) {
          ++opcode_counts[static_cast<std::size_t>(inst.opcode)];
        }
        if (++opcode_profile_samples == 32768) {
          opcode_profile_reported = true;
          report_opcode_profile();
        }
      }
      bool used_direct_terminal = false;
      CachedBlock **link_slot = nullptr;
      IR::LocationDescriptor link_target{0};
      if (cached.condition != IR::Cond::AL &&
          !condition_passed(cached.condition, cpsr)) {
        set_location(cached.condition_failed_location);
        // A translated/optimised block can report zero cycles. Charging zero
        // lets a guest polling loop run forever inside one host timeslice,
        // starving SDL/UIKit event polling. A portable interpreter must always
        // make forward progress toward the host's tick budget.
        host.AddTicks(cached.condition_failed_cycles);
        record_perf(0, cached.condition_failed_cycles);
      } else {
        if (cached.native_entry != nullptr) {
          if (!(this->*cached.native_entry)(cached)) return pending_halt;
        } else {
          for (const PreparedInstruction &inst : cached.instructions) {
            cached.values[inst.name] =
                execute(inst, cached.values, cached.end_location);
            if (!(!pending_halt)) return pending_halt;
          }
        }
        host.AddTicks(cached.cycles);
        record_perf(cached.instructions.size(), cached.cycles);
        using DT = CachedBlock::DirectTerminal;
        switch (cached.direct_terminal) {
        case DT::Link:
          set_location(cached.direct_target);
          used_direct_terminal = true;
          link_slot = &cached.direct_target_block;
          link_target = cached.direct_target;
          break;
        case DT::Dispatch:
          break;
        case DT::If: {
          const bool taken = condition_passed(cached.if_cond, cpsr);
          const CachedBlock::SimpleTerminal &arm =
              taken ? cached.if_then : cached.if_else;
          if (arm.kind == DT::Link) {
            set_location(arm.target);
            used_direct_terminal = true;
            link_slot = taken ? &cached.if_then_block : &cached.if_else_block;
            link_target = arm.target;
          }
          break;
        }
        default:
          if (!apply_terminal(cached.terminal)) return pending_halt;
          break;
        }
        if (!(!pending_halt))
          return pending_halt;
      }
      // Test-only guard for bounded Simulator diagnostics. Keep this disabled
      // in normal/device builds because frequent coroutine yields cost FPS.
      if (!single_step && block_cap != 0 && ++blocks_executed >= block_cap &&
          host.GetTicksRemaining() != 0) {
        host.AddTicks(host.GetTicksRemaining());
      }
      if (single_step) return Dynarmic::HaltReason::Step;
      if (host.GetTicksRemaining() == 0) return static_cast<Dynarmic::HaltReason>(0);
      if (used_direct_terminal) {
        if (*link_slot == nullptr) {
          *link_slot = &block_for(A32::LocationDescriptor{link_target});
          if (cache_profile_enabled) ++direct_link_resolves;
        }
        direct_target_block = *link_slot;
      }
    }
  }
};

PortableInterpreter::PortableInterpreter(PortableInterpreterHost &host)
    : impl(std::make_unique<Impl>(host)) {}
PortableInterpreter::~PortableInterpreter() = default;
std::array<std::uint32_t, 16> &PortableInterpreter::regs() { return impl->regs; }
const std::array<std::uint32_t, 16> &PortableInterpreter::regs() const { return impl->regs; }
std::array<std::uint32_t, 64> &PortableInterpreter::extregs() { return impl->extregs; }
const std::array<std::uint32_t, 64> &PortableInterpreter::extregs() const { return impl->extregs; }
std::uint32_t PortableInterpreter::cpsr() const { return impl->cpsr; }
void PortableInterpreter::set_cpsr(std::uint32_t value) { impl->cpsr = value; }
std::uint32_t PortableInterpreter::fpscr() const { return impl->fpscr; }
void PortableInterpreter::set_fpscr(std::uint32_t value) { impl->fpscr = value; }
void PortableInterpreter::invalidate_cache_range(std::uint32_t start,
                                                 std::uint32_t size) {
  // Lazy dyld binding patches a few stub bytes the first time each import is
  // called, which often happens while a new room loads. Dropping only the
  // overlapping blocks avoids retranslating the whole game at that moment.
  auto &cache = impl->cache;
  const std::uint64_t inval_start = start;
  const std::uint64_t inval_end = inval_start + std::max<std::uint32_t>(size, 1);
  std::unordered_set<const Impl::CachedBlock *> removed;
  for (auto it = cache.begin(); it != cache.end();) {
    const std::uint64_t block_start =
        A32::LocationDescriptor{it->second->ir->Location()}.PC();
    std::uint64_t block_end =
        A32::LocationDescriptor{it->second->end_location}.PC();
    if (block_end <= block_start) block_end = block_start + 4;
    if (block_start < inval_end && inval_start < block_end) {
      removed.insert(it->second.get());
      it = cache.erase(it);
    } else {
      ++it;
    }
  }
  impl->block_l1 = {};
  if (impl->cache_profile_enabled) {
    std::fprintf(stderr,
                 "Portable cache: invalidate %#x+%u removed=%zu kept=%zu\n",
                 start, size, removed.size(), cache.size());
  }
  if (removed.empty()) return;
  for (auto &entry : cache) {
    auto &block = *entry.second;
    if (removed.count(block.direct_target_block)) block.direct_target_block = nullptr;
    if (removed.count(block.if_then_block)) block.if_then_block = nullptr;
    if (removed.count(block.if_else_block)) block.if_else_block = nullptr;
  }
}
Dynarmic::HaltReason PortableInterpreter::run(bool single_step) { return impl->run(single_step); }

} // namespace touchHLE::cpu

extern "C" void touchHLE_portable_take_translate_stats(std::uint64_t *blocks,
                                                        std::uint64_t *ns) {
  using namespace touchHLE::cpu;
  *blocks = g_stall_translate_blocks;
  *ns = g_stall_translate_ns;
  g_stall_translate_blocks = 0;
  g_stall_translate_ns = 0;
}
