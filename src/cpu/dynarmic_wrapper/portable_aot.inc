// Ahead-of-time compiled guest blocks for the portable interpreter.
//
// This file is included inside PortableInterpreter::Impl. Hot blocks are
// emitted as straight-line C++ by a profiling run (TOUCHHLE_AOT_EMIT), then
// compiled into the signed app through zenonia3_aot_blocks.inc. Nothing is
// generated or executed from writable memory at runtime.

using NativeEntry = CachedBlock::NativeEntry;

struct AotEntry {
  NativeEntry fn = nullptr;
  std::uint32_t start_pc = 0;
  std::uint32_t end_pc = 0;
  std::uint64_t code_hash = 0;
};

std::unordered_map<std::uint64_t, AotEntry> aot_entries;
bool aot_verify_enabled = false;
std::string aot_emit_path;
std::size_t aot_emit_limit = 1500;
std::uint64_t aot_attached = 0;
std::uint64_t aot_rejected = 0;
std::uint64_t aot_verify_runs = 0;
std::uint64_t aot_verify_mismatches = 0;
struct AotWriteLog {
  std::uint32_t address;
  std::uint8_t size;
  std::uint64_t old_value;
  std::uint64_t new_value;
};
bool aot_logging_writes = false;
std::vector<AotWriteLog> aot_write_log;

void aot_add(std::uint64_t key, std::uint32_t start_pc, std::uint32_t end_pc,
             std::uint64_t code_hash, NativeEntry fn) {
  aot_entries[key] = AotEntry{fn, start_pc, end_pc, code_hash};
}

#include "zenonia3_aot_blocks.inc"

bool aot_chain_enabled = false;

static bool aot_chainable(const CachedBlock *block) {
  return block->aot_fn != nullptr && block->condition == IR::Cond::AL &&
         !block->hook_pc;
}

// Executes consecutive compiled blocks without returning to the generic
// dispatcher. Ticks are accumulated locally and charged before any exit, and
// the chain stops at the timeslice budget exactly as the generic loop does.
// Returns true when run() must return `out`; otherwise `next` is the linked
// candidate (or null) for the generic loop.
bool run_aot_chain(CachedBlock *cur, CachedBlock *&next, Dynarmic::HaltReason &out) {
  using DT = CachedBlock::DirectTerminal;
  const std::uint64_t budget = host.GetTicksRemaining();
  std::uint64_t used = 0;
  next = nullptr;
  for (;;) {
    if (!(this->*cur->aot_fn)(*cur)) {
      if (used) host.AddTicks(used);
      out = pending_halt;
      return true;
    }
    used += cur->cycles;
    CachedBlock **slot = nullptr;
    IR::LocationDescriptor target{0};
    switch (cur->direct_terminal) {
    case DT::Link:
      set_location(cur->direct_target);
      slot = &cur->direct_target_block;
      target = cur->direct_target;
      break;
    case DT::Dispatch:
      break;
    case DT::If: {
      const bool taken = condition_passed(cur->if_cond, cpsr);
      const CachedBlock::SimpleTerminal &arm = taken ? cur->if_then : cur->if_else;
      if (arm.kind == DT::Link) {
        set_location(arm.target);
        slot = taken ? &cur->if_then_block : &cur->if_else_block;
        target = arm.target;
      }
      break;
    }
    default:
      host.AddTicks(used);
      if (!apply_terminal(cur->terminal) || !(!pending_halt)) {
        out = pending_halt;
        return true;
      }
      if (host.GetTicksRemaining() == 0) {
        out = static_cast<Dynarmic::HaltReason>(0);
        return true;
      }
      return false;
    }
    if (used >= budget) {
      host.AddTicks(used);
      out = static_cast<Dynarmic::HaltReason>(0);
      return true;
    }
    CachedBlock *following;
    if (slot != nullptr) {
      if (*slot == nullptr) *slot = &block_for(A32::LocationDescriptor{target});
      following = *slot;
    } else {
      const A32::LocationDescriptor location = descriptor(false);
      if (is_zenonia_hook_pc(location.PC())) {
        host.AddTicks(used);
        return false;
      }
      following = &block_for(location);
    }
    if (!aot_chainable(following)) {
      host.AddTicks(used);
      next = following->hook_pc ? nullptr : following;
      return false;
    }
    cur = following;
  }
}

void aot_init() {
  aot_verify_enabled = std::getenv("TOUCHHLE_AOT_VERIFY") != nullptr;
  if (const char *path = std::getenv("TOUCHHLE_AOT_EMIT")) {
    aot_emit_path = path;
    aot_profile_enabled = true;
  }
  if (const char *limit = std::getenv("TOUCHHLE_AOT_EMIT_LIMIT")) {
    aot_emit_limit = std::max<std::size_t>(1, std::strtoull(limit, nullptr, 10));
  }
  if (std::getenv("TOUCHHLE_AOT_DISABLE") == nullptr) {
    aot_register_generated_blocks();
  }
  aot_chain_enabled = !aot_verify_enabled && !aot_profile_enabled &&
                      std::getenv("TOUCHHLE_AOT_NO_CHAIN") == nullptr &&
                      !sampled_profile_enabled && !opcode_profile_enabled &&
                      !perf_report_enabled && block_cap == 0;
  std::fprintf(stderr, "touchHLE portable AOT: %zu compiled blocks available%s%s\n",
               aot_entries.size(), aot_verify_enabled ? " (verify mode)" : "",
               aot_chain_enabled ? " (chained)" : "");
}

std::uint64_t aot_code_hash(std::uint32_t start, std::uint32_t end) {
  std::uint64_t hash = 0xcbf29ce484222325ULL;
  for (std::uint32_t address = start; address < end; ++address) {
    std::uint8_t byte = 0;
    if (!direct_memory_read(address, byte)) {
      const auto word = host.MemoryReadCode(address & ~3U);
      if (!word) return 0;
      byte = std::uint8_t(*word >> ((address & 3U) * 8));
    }
    hash = (hash ^ byte) * 0x100000001b3ULL;
  }
  return hash;
}

static bool aot_code_range(const CachedBlock &block, std::uint32_t &start,
                           std::uint32_t &end) {
  start = A32::LocationDescriptor{block.ir->Location()}.PC();
  end = A32::LocationDescriptor{block.end_location}.PC();
  return end > start && end - start <= 4096;
}

void aot_attach(CachedBlock &block, std::uint64_t key) {
  const auto it = aot_entries.find(key);
  if (it == aot_entries.end()) return;
  std::uint32_t start, end;
  if (!aot_code_range(block, start, end) || start != it->second.start_pc ||
      end != it->second.end_pc ||
      aot_code_hash(start, end) != it->second.code_hash) {
    if (++aot_rejected <= 8) {
      std::fprintf(stderr, "touchHLE portable AOT: rejected block %016llx\n",
                   static_cast<unsigned long long>(key));
    }
    return;
  }
  block.aot_fn = it->second.fn;
  block.native_entry = aot_verify_enabled ? &Impl::aot_verify_block : it->second.fn;
  ++aot_attached;
}

template <typename T>
__attribute__((always_inline)) inline bool aot_read(std::uint32_t address, T &out) {
  if (__builtin_expect(direct_memory_range_is_valid(address, sizeof(T)), 1)) {
    std::memcpy(&out, direct_memory + address, sizeof(T));
    return true;
  }
  out = guest_read<T>(address);
  return !pending_halt;
}

template <typename T>
__attribute__((always_inline)) inline bool aot_write(std::uint32_t address, T value) {
  if (__builtin_expect(direct_memory_range_is_valid(address, sizeof(T)), 1)) {
    if (__builtin_expect(aot_logging_writes, 0)) {
      T old;
      std::memcpy(&old, direct_memory + address, sizeof(T));
      aot_write_log.push_back({address, std::uint8_t(sizeof(T)), std::uint64_t(old), std::uint64_t(value)});
    }
    std::memcpy(direct_memory + address, &value, sizeof(T));
    return true;
  }
  if (__builtin_expect(aot_logging_writes, 0)) {
    const T old = guest_read<T>(address);
    aot_write_log.push_back({address, std::uint8_t(sizeof(T)), std::uint64_t(old), std::uint64_t(value)});
  }
  if constexpr (sizeof(T) == 1) host.MemoryWrite8(address, value);
  else if constexpr (sizeof(T) == 2) host.MemoryWrite16(address, value);
  else host.MemoryWrite32(address, value);
  return !pending_halt;
}

std::uint64_t aot_raw_load(std::uint32_t address, std::uint8_t size) {
  if (size == 1) return guest_read<std::uint8_t>(address);
  if (size == 2) return guest_read<std::uint16_t>(address);
  return guest_read<std::uint32_t>(address);
}

void aot_raw_store(std::uint32_t address, std::uint8_t size, std::uint64_t value) {
  if (size == 1) host.MemoryWrite8(address, std::uint8_t(value));
  else if (size == 2) host.MemoryWrite16(address, std::uint16_t(value));
  else host.MemoryWrite32(address, std::uint32_t(value));
}

bool aot_interpret_block(CachedBlock &block) {
  for (const PreparedInstruction &inst : block.instructions) {
    block.values[inst.name] = execute(inst, block.values, block.end_location);
    if (!(!pending_halt)) return false;
  }
  return true;
}

bool aot_block_has_side_effect_calls(const CachedBlock &block) const {
  for (const PreparedInstruction &inst : block.instructions) {
    if (inst.opcode == IR::Opcode::A32CallSupervisor) return true;
  }
  return false;
}

// Runs the compiled block, rolls back its register and memory effects, runs
// the generic interpreter on the same state, and reports any difference. The
// interpreter result is kept, so verify mode is always as correct as before.
bool aot_verify_block(CachedBlock &block) {
  if (aot_block_has_side_effect_calls(block)) {
    return aot_interpret_block(block);
  }
  const auto regs0 = regs;
  const auto extregs0 = extregs;
  const std::uint32_t cpsr0 = cpsr, fpscr0 = fpscr;
  const bool check0 = check_bit;
  aot_write_log.clear();
  aot_logging_writes = true;
  const bool ok_aot = (this->*block.aot_fn)(block);
  aot_logging_writes = false;
  const auto regs1 = regs;
  const auto extregs1 = extregs;
  const std::uint32_t cpsr1 = cpsr, fpscr1 = fpscr;
  const bool check1 = check_bit;
  const auto log = aot_write_log;
  for (auto it = log.rbegin(); it != log.rend(); ++it) {
    aot_raw_store(it->address, it->size, it->old_value);
  }
  regs = regs0;
  extregs = extregs0;
  cpsr = cpsr0;
  fpscr = fpscr0;
  check_bit = check0;
  host.clear_pending_halt_reason();
  const bool ok_interp = aot_interpret_block(block);
  ++aot_verify_runs;
  bool same = ok_aot == ok_interp && regs == regs1 && extregs == extregs1 &&
              cpsr == cpsr1 && fpscr == fpscr1 && check_bit == check1;
  std::unordered_map<std::uint32_t, std::uint8_t> final_bytes;
  for (const AotWriteLog &write : log) {
    for (std::uint8_t i = 0; i < write.size; ++i) {
      final_bytes[write.address + i] = std::uint8_t(write.new_value >> (8 * i));
    }
  }
  for (const auto &[address, byte] : final_bytes) {
    if (std::uint8_t(aot_raw_load(address, 1)) != byte) same = false;
  }
  if (!same && ++aot_verify_mismatches <= 32) {
    std::fprintf(stderr,
                 "Z3AOT verify mismatch pc=%08x ok=%d/%d cpsr=%08x/%08x",
                 A32::LocationDescriptor{block.ir->Location()}.PC(),
                 ok_aot, ok_interp, cpsr1, cpsr);
    for (std::size_t r = 0; r < 16; ++r) {
      if (regs[r] != regs1[r]) {
        std::fprintf(stderr, " r%zu=%08x/%08x", r, regs1[r], regs[r]);
      }
    }
    std::fprintf(stderr, "\n");
  }
  if ((aot_verify_runs & ((1U << 20) - 1)) == 0) {
    std::fprintf(stderr, "Z3AOT verify runs=%llu mismatches=%llu attached=%llu\n",
                 static_cast<unsigned long long>(aot_verify_runs),
                 static_cast<unsigned long long>(aot_verify_mismatches),
                 static_cast<unsigned long long>(aot_attached));
  }
  return ok_interp;
}

// ---- Emitter ---------------------------------------------------------------

static std::string aot_hex(std::uint64_t value) {
  char buffer[32];
  std::snprintf(buffer, sizeof(buffer), "0x%llxULL",
                static_cast<unsigned long long>(value));
  return buffer;
}

std::string aot_res(const PreparedInstruction &inst, unsigned i) const {
  const std::uint8_t bit = std::uint8_t(1U << i);
  if (inst.immediate_mask & bit) return "Result{u128(" + aot_hex(lo64(inst.payloads[i])) + ")}";
  if (inst.nzcv_mask & bit) return "Result{u128(cpsr & 0xf0000000U)}";
  if (inst.result_mask & bit) return "v" + std::to_string(lo64(inst.payloads[i]));
  const IR::Value &value = inst.args[i];
  if (value.IsEmpty()) return "Result{}";
  if (value.IsImmediate()) {
    if (value.GetType() == IR::Type::NZCVFlags) {
      return "Result{u128(cpsr & 0xf0000000U), cpsr & 0xf0000000U, false, false, true}";
    }
    // Metadata immediates (AccType, Cond, ...) evaluate to an empty Result
    // in the interpreter; opcodes that need them read the IR directly.
    return "Result{}";
  }
  const IR::Inst *source = value.GetInstRecursive();
  if (!source) return "Result{}";
  return "v" + std::to_string(source->GetName());
}

std::string aot_arg(const PreparedInstruction &inst, unsigned i) const {
  const std::uint8_t bit = std::uint8_t(1U << i);
  if (inst.immediate_mask & bit) return "std::uint64_t(" + aot_hex(lo64(inst.payloads[i])) + ")";
  if (inst.nzcv_mask & bit) return "std::uint64_t(cpsr & 0xf0000000U)";
  const std::string r = aot_res(inst, i);
  if (r.empty()) return "";
  if (r == "Result{}") return "std::uint64_t(0)";
  return "lo64(" + r + ".value)";
}

std::string aot_v128(const PreparedInstruction &inst, unsigned i) const {
  const std::string r = aot_res(inst, i);
  if (r.empty()) return "";
  return "(" + r + ").value";
}

static std::size_t aot_reg(const PreparedInstruction &inst, unsigned i) {
  return inst.a32_register_mask & (1U << i)
             ? static_cast<std::size_t>(inst.payloads[i])
             : A32::RegNumber(inst.args[i].GetA32RegRef());
}

static std::uint32_t aot_extreg(const PreparedInstruction &inst, unsigned i) {
  return inst.a32_ext_register_mask & (1U << i)
             ? static_cast<std::uint32_t>(inst.payloads[i])
             : static_cast<std::uint32_t>(inst.args[i].GetA32ExtRegRef());
}

// Returns false when the block uses an opcode the emitter does not handle.
mutable std::unordered_map<std::string, std::uint64_t> aot_skip_reasons;

bool aot_emit_instruction(const CachedBlock &block, const PreparedInstruction &inst,
                          std::string &out) const {
  using O = IR::Opcode;
  const std::string v = "v" + std::to_string(inst.name);
  std::string a0, a1, a2;
  for (unsigned i = 0; i < 3; ++i) {
    std::string &slot = i == 0 ? a0 : i == 1 ? a1 : a2;
    if (inst.args[i].IsEmpty()) continue;
    const IR::Type type = inst.args[i].GetType();
    if (type == IR::Type::A32Reg || type == IR::Type::A32ExtReg) continue;
    slot = aot_arg(inst, i);
    if (slot.empty()) {
      aot_skip_reasons["operand:" + IR::GetNameOf(type)]++;
      return false;
    }
  }
  const auto bits_of = [&](unsigned i) {
    return inst.args[i].GetType() == IR::Type::U64 ? "64" : "32";
  };
  const auto ext = [&](unsigned i) {
    return "static_cast<A32::ExtReg>(" + std::to_string(aot_extreg(inst, i)) + "U)";
  };
  const auto halt_check = std::string(" if (!(!pending_halt)) return false;");
  std::string s;
  switch (inst.opcode) {
  case O::PushRSB: break;
  case O::A32SetCheckBit: s = "check_bit = " + a0 + " != 0;"; break;
  case O::A32GetRegister: s = v + ".value = regs[" + std::to_string(aot_reg(inst, 0)) + "];"; break;
  case O::A32SetRegister: s = "regs[" + std::to_string(aot_reg(inst, 0)) + "] = std::uint32_t(" + a1 + ");"; break;
  case O::A32GetExtendedRegister32: s = v + ".value = extregs[A32::RegNumber(" + ext(0) + ")];"; break;
  case O::A32SetExtendedRegister32: s = "extregs[A32::RegNumber(" + ext(0) + ")] = std::uint32_t(" + a1 + ");"; break;
  case O::A32GetExtendedRegister64: s = v + ".value = get_ext64(" + ext(0) + ");"; break;
  case O::A32SetExtendedRegister64: s = "set_ext64(" + ext(0) + ", " + a1 + ");"; break;
  case O::A32GetVector: s = v + ".value = get_vector(" + ext(0) + ");"; break;
  case O::A32SetVector: s = "set_vector(" + ext(0) + ", " + aot_v128(inst, 1) + ");"; break;
  case O::A32GetCFlag: s = v + ".value = (cpsr >> 29) & 1;"; break;
  case O::A32GetFpscrNZCV: s = v + ".value = fpscr & 0xf0000000U;"; break;
  case O::A32SetFpscrNZCV: s = "fpscr = (fpscr & 0x0fffffffU) | (std::uint32_t(" + a0 + ") & 0xf0000000U);"; break;
  case O::A32SetCpsrNZCV:
  case O::A32SetCpsrNZCVRaw: s = "cpsr = (cpsr & 0x0fffffffU) | (std::uint32_t(" + a0 + ") & 0xf0000000U);"; break;
  case O::A32SetCpsrNZ: s = "cpsr = (cpsr & 0x3fffffffU) | (std::uint32_t(" + a0 + ") & 0xc0000000U);"; break;
  case O::A32SetCpsrNZC: s = "cpsr = (cpsr & 0x1fffffffU) | (std::uint32_t(" + a0 + ") & 0xc0000000U) | ((" + a1 + ") ? 0x20000000U : 0);"; break;
  case O::A32BXWritePC:
    s = "{ const std::uint32_t t = std::uint32_t(" + a0 + "); const bool th = t & 1; regs[15] = t & (th ? ~1U : ~3U); cpsr = (cpsr & ~(1U << 5)) | (th ? 1U << 5 : 0); }";
    break;
  case O::A32UpdateUpperLocationDescriptor: {
    const A32::LocationDescriptor end{block.end_location};
    const std::uint32_t cm = A32::LocationDescriptor::CPSR_MODE_MASK;
    const std::uint32_t fm = A32::LocationDescriptor::FPSCR_MODE_MASK;
    char buffer[256];
    std::snprintf(buffer, sizeof(buffer),
                  "cpsr = (cpsr & ~0x%xU) | 0x%xU; fpscr = (fpscr & ~0x%xU) | 0x%xU;",
                  cm, end.CPSR().Value() & cm, fm, end.FPSCR().Value() & fm);
    s = buffer;
    break;
  }
  case O::A32CallSupervisor: s = "host.CallSVC(std::uint32_t(" + a0 + "));" + halt_check; break;
  case O::GetCarryFromOp: s = v + ".value = " + aot_res(inst, 0) + ".carry;"; break;
  case O::GetOverflowFromOp: s = v + ".value = " + aot_res(inst, 0) + ".overflow;"; break;
  case O::GetNZCVFromOp:
    s = "{ const Result p = " + aot_res(inst, 0) + "; " + v + ".value = p.has_nzcv ? p.nzcv : nz_flags(lo64(p.value), " + bits_of(0) + "); }";
    break;
  case O::GetNZFromOp: s = v + ".value = nz_flags(lo64(" + aot_res(inst, 0) + ".value), " + bits_of(0) + ");"; break;
  case O::GetCFlagFromNZCV: s = v + ".value = (" + a0 + " >> 29) & 1;"; break;
  case O::Pack2x32To1x64: s = v + ".value = std::uint64_t(std::uint32_t(" + a0 + ")) | (std::uint64_t(std::uint32_t(" + a1 + ")) << 32);"; break;
  case O::LeastSignificantWord: s = v + ".value = std::uint32_t(" + a0 + ");"; break;
  case O::LeastSignificantHalf: s = v + ".value = std::uint16_t(" + a0 + ");"; break;
  case O::LeastSignificantByte: s = v + ".value = std::uint8_t(" + a0 + ");"; break;
  case O::MostSignificantWord: s = v + ".value = (" + a0 + ") >> 32; " + v + ".carry = ((" + a0 + ") >> 31) & 1;"; break;
  case O::IsZero32: s = v + ".value = std::uint32_t(" + a0 + ") == 0;"; break;
  case O::LogicalShiftLeft32:
  case O::LogicalShiftRight32:
  case O::ArithmeticShiftRight32:
  case O::RotateRight32:
    s = v + " = shift32(IR::Opcode::" + IR::GetNameOf(inst.opcode) + ", std::uint32_t(" + a0 + "), unsigned(" + a1 + ") & 0xff, (" + a2 + ") != 0);";
    break;
  case O::Add32: s = v + " = add32(std::uint32_t(" + a0 + "), std::uint32_t(" + a1 + "), (" + a2 + ") != 0);"; break;
  case O::Sub32: s = v + " = sub32(std::uint32_t(" + a0 + "), std::uint32_t(" + a1 + "), (" + a2 + ") != 0);"; break;
  case O::Mul32: s = v + ".value = std::uint32_t(" + a0 + ") * std::uint32_t(" + a1 + ");"; break;
  case O::Mul64: s = v + ".value = std::uint64_t(" + a0 + ") * std::uint64_t(" + a1 + ");"; break;
  case O::And32: s = v + ".value = std::uint32_t(" + a0 + ") & std::uint32_t(" + a1 + ");"; break;
  case O::AndNot32: s = v + ".value = std::uint32_t(" + a0 + ") & ~std::uint32_t(" + a1 + ");"; break;
  case O::Eor32: s = v + ".value = std::uint32_t(" + a0 + ") ^ std::uint32_t(" + a1 + ");"; break;
  case O::Or32: s = v + ".value = std::uint32_t(" + a0 + ") | std::uint32_t(" + a1 + ");"; break;
  case O::Not32: s = v + ".value = ~std::uint32_t(" + a0 + ");"; break;
  case O::SignExtendByteToWord: s = v + ".value = std::uint32_t(std::int32_t(std::int8_t(" + a0 + ")));"; break;
  case O::SignExtendHalfToWord: s = v + ".value = std::uint32_t(std::int32_t(std::int16_t(" + a0 + ")));"; break;
  case O::SignExtendWordToLong: s = v + ".value = std::uint64_t(std::int64_t(std::int32_t(" + a0 + ")));"; break;
  case O::ZeroExtendByteToWord: s = v + ".value = std::uint8_t(" + a0 + ");"; break;
  case O::ZeroExtendHalfToWord: s = v + ".value = std::uint16_t(" + a0 + ");"; break;
  case O::ZeroExtendWordToLong: s = v + ".value = std::uint32_t(" + a0 + ");"; break;
  case O::ByteReverseHalf:
    s = "{ const std::uint16_t x = std::uint16_t(" + a0 + "); " + v + ".value = std::uint16_t((x >> 8) | (x << 8)); }";
    break;
  case O::CountLeadingZeros32:
    s = "{ const std::uint32_t x = std::uint32_t(" + a0 + "); " + v + ".value = x ? __builtin_clz(x) : 32; }";
    break;
  case O::A32ReadMemory8: s = "{ std::uint8_t t; if (!aot_read(std::uint32_t(" + a1 + "), t)) return false; " + v + ".value = t; }"; break;
  case O::A32ReadMemory16: s = "{ std::uint16_t t; if (!aot_read(std::uint32_t(" + a1 + "), t)) return false; " + v + ".value = t; }"; break;
  case O::A32ReadMemory32: s = "{ std::uint32_t t; if (!aot_read(std::uint32_t(" + a1 + "), t)) return false; " + v + ".value = t; }"; break;
  case O::A32WriteMemory8: s = "if (!aot_write(std::uint32_t(" + a1 + "), std::uint8_t(" + a2 + "))) return false;"; break;
  case O::A32WriteMemory16: s = "if (!aot_write(std::uint32_t(" + a1 + "), std::uint16_t(" + a2 + "))) return false;"; break;
  case O::A32WriteMemory32: s = "if (!aot_write(std::uint32_t(" + a1 + "), std::uint32_t(" + a2 + "))) return false;"; break;
  case O::FPAdd64: case O::FPSub64: case O::FPMul64: case O::FPDiv64: {
    const char *op = inst.opcode == O::FPAdd64 ? "+" : inst.opcode == O::FPSub64 ? "-" : inst.opcode == O::FPMul64 ? "*" : "/";
    s = v + ".value = bit_copy<std::uint64_t>(bit_copy<double>(std::uint64_t(" + a0 + ")) " + op + " bit_copy<double>(std::uint64_t(" + a1 + ")));";
    break;
  }
  case O::FPCompare64: case O::FPCompare32: {
    const std::string t = inst.opcode == O::FPCompare64 ? "double" : "float";
    const std::string w = inst.opcode == O::FPCompare64 ? "std::uint64_t" : "std::uint32_t";
    s = "{ const " + t + " x = bit_copy<" + t + ">(" + w + "(" + a0 + ")), y = bit_copy<" + t + ">(" + w + "(" + a1 + ")); " + v +
        ".value = (std::isnan(x) || std::isnan(y)) ? 0x30000000U : x == y ? 0x60000000U : x < y ? 0x80000000U : 0x20000000U; }";
    break;
  }
  case O::FPDiv32:
    s = v + ".value = bit_copy<std::uint32_t>(bit_copy<float>(std::uint32_t(" + a0 + ")) / bit_copy<float>(std::uint32_t(" + a1 + ")));";
    break;
  case O::FPDoubleToSingle:
    s = v + ".value = bit_copy<std::uint32_t>(static_cast<float>(bit_copy<double>(std::uint64_t(" + a0 + "))));";
    break;
  case O::FPDoubleToFixedS32: case O::FPSingleToFixedS32: {
    const std::string x = inst.opcode == O::FPDoubleToFixedS32
                              ? "bit_copy<double>(std::uint64_t(" + a0 + "))"
                              : "double(bit_copy<float>(std::uint32_t(" + a0 + ")))";
    s = "{ const double r = rounded(std::ldexp(" + x + ", int(" + a1 + ")), std::uint8_t(" + a2 + ")); " + v +
        ".value = std::uint32_t(std::int32_t(std::clamp(r, double(std::numeric_limits<std::int32_t>::min()), double(std::numeric_limits<std::int32_t>::max())))); }";
    break;
  }
  case O::FPFixedS32ToSingle:
    s = v + ".value = bit_copy<std::uint32_t>(static_cast<float>(std::ldexp(double(std::int32_t(" + a0 + ")), -int(" + a1 + "))));";
    break;
  case O::FPFixedS32ToDouble:
    s = v + ".value = bit_copy<std::uint64_t>(std::ldexp(double(std::int32_t(" + a0 + ")), -int(" + a1 + ")));";
    break;
  case O::VectorAnd: s = v + ".value = " + aot_v128(inst, 0) + " & " + aot_v128(inst, 1) + ";"; break;
  case O::VectorAndNot: s = v + ".value = " + aot_v128(inst, 0) + " & ~" + aot_v128(inst, 1) + ";"; break;
  case O::VectorEor: s = v + ".value = " + aot_v128(inst, 0) + " ^ " + aot_v128(inst, 1) + ";"; break;
  case O::VectorNot: s = v + ".value = ~" + aot_v128(inst, 0) + ";"; break;
  case O::VectorOr: s = v + ".value = " + aot_v128(inst, 0) + " | " + aot_v128(inst, 1) + ";"; break;
  case O::VectorZeroUpper: s = v + ".value = std::uint64_t(" + aot_v128(inst, 0) + ");"; break;
  default:
    aot_skip_reasons[IR::GetNameOf(inst.opcode)]++;
    return false;
  }
  if (!s.empty()) out += "    " + s + "\n";
  return true;
}

bool aot_emit_block(std::uint64_t key, const CachedBlock &block, std::string &body,
                    std::string &registration) {
  std::uint32_t start, end;
  if (!aot_code_range(block, start, end)) {
    aot_skip_reasons["code-range"]++;
    return false;
  }
  const std::uint64_t hash = aot_code_hash(start, end);
  if (hash == 0) {
    aot_skip_reasons["code-hash"]++;
    return false;
  }
  std::string code;
  std::string declarations = "    Result";
  bool first = true;
  for (const PreparedInstruction &inst : block.instructions) {
    if (!aot_emit_instruction(block, inst, code)) return false;
    declarations += std::string(first ? " " : ", ") + "v" + std::to_string(inst.name) + "{}";
    first = false;
  }
  declarations += ";\n";
  char name[64];
  std::snprintf(name, sizeof(name), "aot_%016llx", static_cast<unsigned long long>(key));
  char header[160];
  std::snprintf(header, sizeof(header), "// pc=%08x end=%08x ir=%zu\n", start, end,
                block.instructions.size());
  body += header;
  body += "bool " + std::string(name) + "(CachedBlock &) {\n";
  if (!block.instructions.empty()) body += declarations;
  body += code;
  body += "    return true;\n}\n\n";
  char reg[256];
  std::snprintf(reg, sizeof(reg), "  aot_add(0x%016llxULL, 0x%08xU, 0x%08xU, 0x%016llxULL, &Impl::%s);\n",
                static_cast<unsigned long long>(key), start, end,
                static_cast<unsigned long long>(hash), name);
  registration += reg;
  return true;
}

void aot_emit_source() {
  if (aot_emit_path.empty()) return;
  std::vector<std::pair<std::uint64_t, std::uint64_t>> hottest;
  for (const auto &[key, block] : cache) {
    if (block->execution_count != 0) hottest.emplace_back(key, block->execution_count);
  }
  std::sort(hottest.begin(), hottest.end(),
            [](const auto &a, const auto &b) { return a.second > b.second; });
  std::string body, registration;
  std::size_t emitted = 0, skipped = 0;
  std::uint64_t covered = 0, total = 0;
  for (const auto &[key, count] : hottest) total += count;
  for (const auto &[key, count] : hottest) {
    if (emitted >= aot_emit_limit) break;
    if (aot_emit_block(key, *cache.at(key), body, registration)) {
      ++emitted;
      covered += count;
    } else {
      ++skipped;
    }
  }
  const std::string temp = aot_emit_path + ".tmp";
  if (FILE *file = std::fopen(temp.c_str(), "w")) {
    std::fprintf(file, "// Generated by TOUCHHLE_AOT_EMIT. Blocks=%zu coverage=%.2f%%\n"
                       "#pragma clang diagnostic ignored \"-Wunused-variable\"\n"
                       "#pragma clang diagnostic ignored \"-Wunused-but-set-variable\"\n\n",
                 emitted, total ? 100.0 * double(covered) / double(total) : 0.0);
    std::fputs(body.c_str(), file);
    std::fprintf(file, "void aot_register_generated_blocks() {\n%s}\n", registration.c_str());
    std::fclose(file);
    std::rename(temp.c_str(), aot_emit_path.c_str());
  }
  for (const auto &[reason, count] : aot_skip_reasons) {
    std::fprintf(stderr, "Z3AOT skip reason=%s blocks=%llu\n", reason.c_str(),
                 static_cast<unsigned long long>(count));
  }
  aot_skip_reasons.clear();
  std::fprintf(stderr, "Z3AOT emitted blocks=%zu skipped=%zu coverage=%.2f%% path=%s\n",
               emitted, skipped, total ? 100.0 * double(covered) / double(total) : 0.0,
               aot_emit_path.c_str());
}
