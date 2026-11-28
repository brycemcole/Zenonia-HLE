/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
#include <cstdint>
#include <cstdlib>
#include <cstdio>
#include <cstring>

#if defined(__APPLE__)
#include <TargetConditionals.h>
#else
#define TARGET_OS_IPHONE 0
#define TARGET_OS_SIMULATOR 0
#endif

// iOS cannot allocate executable JIT memory under normal signing. Keep the
// phone on the portable path; the simulator can opt into Dynarmic's host JIT
// for a performance ceiling experiment with an explicit build flag.
#if defined(TOUCHHLE_FORCE_DYNARMIC_JIT)
#define TOUCHHLE_PORTABLE_CPU 0
#elif TARGET_OS_SIMULATOR
#define TOUCHHLE_PORTABLE_CPU 0
#else
#define TOUCHHLE_PORTABLE_CPU TARGET_OS_IPHONE
#endif

#include "dynarmic/interface/A32/a32.h"
#include "dynarmic/interface/A32/config.h"
#include "dynarmic/interface/A32/coprocessor.h"
#include "dynarmic/interface/exclusive_monitor.h"
#include "portable_interpreter.h"

namespace touchHLE::cpu {

using VAddr = std::uint32_t;

// Types and functions defined in Rust
extern "C" {
struct touchHLE_Mem;
std::uint8_t touchHLE_cpu_read_u8(touchHLE_Mem *mem, VAddr addr, bool *error);
std::uint16_t touchHLE_cpu_read_u16(touchHLE_Mem *mem, VAddr addr, bool *error);
std::uint32_t touchHLE_cpu_read_u32(touchHLE_Mem *mem, VAddr addr, bool *error);
std::uint64_t touchHLE_cpu_read_u64(touchHLE_Mem *mem, VAddr addr, bool *error);
bool touchHLE_cpu_write_u8(touchHLE_Mem *mem, VAddr addr, std::uint8_t value);
bool touchHLE_cpu_write_u16(touchHLE_Mem *mem, VAddr addr, std::uint16_t value);
bool touchHLE_cpu_write_u32(touchHLE_Mem *mem, VAddr addr, std::uint32_t value);
bool touchHLE_cpu_write_u64(touchHLE_Mem *mem, VAddr addr, std::uint64_t value);
struct touchHLE_DynarmicContext {
  std::array<std::uint32_t, 16> regs;
  std::array<std::uint32_t, 64> extregs;
  std::uint32_t cpsr;
  std::uint32_t fpscr;
};
}

const auto HaltReasonSvc = Dynarmic::HaltReason::UserDefined1;
const auto HaltReasonUndefinedInstruction = Dynarmic::HaltReason::UserDefined2;
const auto HaltReasonBreakpoint = Dynarmic::HaltReason::UserDefined3;

class Environment final : public PortableInterpreterHost {
public:
  Dynarmic::A32::Jit *cpu = nullptr;
  touchHLE_Mem *mem = nullptr;
  std::uint64_t ticks_remaining;
  uint32_t halting_svc;
  Dynarmic::HaltReason pending_halt = static_cast<Dynarmic::HaltReason>(0);

  void request_halt(Dynarmic::HaltReason reason) {
    pending_halt |= reason;
    if (cpu) {
      cpu->HaltExecution(reason);
    }
  }

  Dynarmic::HaltReason pending_halt_reason() const override {
    return pending_halt;
  }

  const Dynarmic::HaltReason &pending_halt_reason_ref() const override {
    return pending_halt;
  }

  void clear_pending_halt_reason() override {
    pending_halt = static_cast<Dynarmic::HaltReason>(0);
  }

  std::uint8_t *portable_direct_memory() const override {
    return direct_memory;
  }

  std::uint64_t portable_direct_memory_null_segment_size() const override {
    return null_segment_size;
  }

  void configure_portable_direct_memory(void *ptr, size_t null_page_count) {
    constexpr std::uint64_t kGuestAddressSpaceSize =
        std::uint64_t{1} << 32;
    constexpr size_t kPageSize = 0x1000;
    if (null_page_count > kGuestAddressSpaceSize / kPageSize) {
      std::fprintf(stderr, "Portable CPU: invalid null-page count %zu\n",
                   null_page_count);
      std::abort();
    }
    direct_memory = static_cast<std::uint8_t *>(ptr);
    null_segment_size =
        static_cast<std::uint64_t>(null_page_count) * kPageSize;
  }

private:
  std::uint8_t *direct_memory = nullptr;
  std::uint64_t null_segment_size = 0;

  bool direct_range_is_valid(VAddr vaddr, size_t size) const {
    constexpr std::uint64_t kGuestAddressSpaceSize =
        std::uint64_t{1} << 32;
    const std::uint64_t start = vaddr;
    return start >= null_segment_size &&
           start + size <= kGuestAddressSpaceSize;
  }

  template <typename T>
  bool portable_direct_read(VAddr vaddr, T &value) {
    if (!direct_memory) return false;
    if (!direct_range_is_valid(vaddr, sizeof(T))) {
      value = {};
      request_halt(Dynarmic::HaltReason::MemoryAbort);
      return true;
    }
    std::memcpy(&value, direct_memory + vaddr, sizeof(T));
    return true;
  }

  template <typename T>
  bool portable_direct_write(VAddr vaddr, T value) {
    if (!direct_memory) return false;
    if (!direct_range_is_valid(vaddr, sizeof(T))) {
      request_halt(Dynarmic::HaltReason::MemoryAbort);
      return true;
    }
    std::memcpy(direct_memory + vaddr, &value, sizeof(T));
    return true;
  }

  std::uint8_t MemoryRead8(VAddr vaddr) override {
    std::uint8_t direct_value;
    if (portable_direct_read(vaddr, direct_value)) return direct_value;
    bool error;
    auto value = touchHLE_cpu_read_u8(mem, vaddr, &error);
    if (error) {
      request_halt(Dynarmic::HaltReason::MemoryAbort);
    }
    return value;
  }
  std::uint16_t MemoryRead16(VAddr vaddr) override {
    std::uint16_t direct_value;
    if (portable_direct_read(vaddr, direct_value)) return direct_value;
    bool error;
    auto value = touchHLE_cpu_read_u16(mem, vaddr, &error);
    if (error) {
      request_halt(Dynarmic::HaltReason::MemoryAbort);
    }
    return value;
  }
  std::uint32_t MemoryRead32(VAddr vaddr) override {
    std::uint32_t direct_value;
    if (portable_direct_read(vaddr, direct_value)) return direct_value;
    bool error;
    auto value = touchHLE_cpu_read_u32(mem, vaddr, &error);
    if (error) {
      request_halt(Dynarmic::HaltReason::MemoryAbort);
    }
    return value;
  }
  std::uint64_t MemoryRead64(VAddr vaddr) override {
    std::uint64_t direct_value;
    if (portable_direct_read(vaddr, direct_value)) return direct_value;
    bool error;
    auto value = touchHLE_cpu_read_u64(mem, vaddr, &error);
    if (error) {
      request_halt(Dynarmic::HaltReason::MemoryAbort);
    }
    return value;
  }

  std::optional<std::uint32_t> MemoryReadCode(VAddr vaddr) override {
    if (direct_memory) {
      if (!direct_range_is_valid(vaddr, sizeof(std::uint32_t))) {
        return std::nullopt;
      }
      std::uint32_t value;
      std::memcpy(&value, direct_memory + vaddr, sizeof(value));
      return value;
    }
    bool error;
    auto value = touchHLE_cpu_read_u32(mem, vaddr, &error);
    if (error) {
      return std::nullopt;
    } else {
      return value;
    }
  }

  void MemoryWrite8(VAddr vaddr, std::uint8_t value) override {
    if (portable_direct_write(vaddr, value)) return;
    if (touchHLE_cpu_write_u8(mem, vaddr, value)) {
      request_halt(Dynarmic::HaltReason::MemoryAbort);
    }
  }
  void MemoryWrite16(VAddr vaddr, std::uint16_t value) override {
    if (portable_direct_write(vaddr, value)) return;
    if (touchHLE_cpu_write_u16(mem, vaddr, value)) {
      request_halt(Dynarmic::HaltReason::MemoryAbort);
    }
  }
  void MemoryWrite32(VAddr vaddr, std::uint32_t value) override {
    if (portable_direct_write(vaddr, value)) return;
    if (touchHLE_cpu_write_u32(mem, vaddr, value)) {
      request_halt(Dynarmic::HaltReason::MemoryAbort);
    }
  }
  void MemoryWrite64(VAddr vaddr, std::uint64_t value) override {
    if (portable_direct_write(vaddr, value)) return;
    if (touchHLE_cpu_write_u64(mem, vaddr, value)) {
      request_halt(Dynarmic::HaltReason::MemoryAbort);
    }
  }

  bool MemoryWriteExclusive8(VAddr, std::uint8_t, std::uint8_t) override {
    std::fprintf(stderr, "MemoryWriteExclusive8: TODO");
    abort();
  }
  bool MemoryWriteExclusive16(VAddr, std::uint16_t, std::uint16_t) override {
    std::fprintf(stderr, "MemoryWriteExclusive16: TODO");
    abort();
  }
  bool MemoryWriteExclusive32(VAddr addr, std::uint32_t value,
                              std::uint32_t expected) override {
    // As long as we stay single threaded on the host side,
    // this implementation is OK
    // TODO: revisit once (if) we switch to a host multi-threading
    if (MemoryRead32(addr) != expected) {
      // TODO: implement CAS mechanism or similar
      // (be aware that implementation may need to be platform specific!)
      std::fprintf(stderr, "MemoryWriteExclusive32: expected %u, got %u\n",
                   expected, MemoryRead32(addr));
      abort();
    }
    MemoryWrite32(addr, value);
    return true;
  }
  bool MemoryWriteExclusive64(VAddr, std::uint64_t, std::uint64_t) override {
    std::fprintf(stderr, "MemoryWriteExclusive64: TODO");
    abort();
  }

  void InterpreterFallback(std::uint32_t, size_t) override {
    request_halt(HaltReasonUndefinedInstruction);
  }
  void CallSVC(std::uint32_t svc) override {
    halting_svc = svc;
    request_halt(HaltReasonSvc);
  }
  void ExceptionRaised(VAddr pc, Dynarmic::A32::Exception exception) override {
    // MemoryReadCode returned nullopt
    if (exception == Dynarmic::A32::Exception::NoExecuteFault) {
      request_halt(Dynarmic::HaltReason::MemoryAbort);
    } else if (exception == Dynarmic::A32::Exception::UndefinedInstruction) {
      request_halt(HaltReasonUndefinedInstruction);
    } else if (exception == Dynarmic::A32::Exception::Breakpoint) {
      request_halt(HaltReasonBreakpoint);
    } else {
      std::fprintf(stderr, "ExceptionRaised: unexpected exception %u at %x\n",
                   unsigned(exception), pc);
      abort();
    }
  }
  void AddTicks(std::uint64_t ticks) override {
    if (ticks > ticks_remaining) {
      ticks_remaining = 0;
      return;
    }
    ticks_remaining -= ticks;
  }
  std::uint64_t GetTicksRemaining() override { return ticks_remaining; }
};

class ArmDynarmicCP15 : public Dynarmic::A32::Coprocessor {
  std::uint32_t addr = 0;

public:
  using CoprocReg = Dynarmic::A32::CoprocReg;

  CallbackOrAccessOneWord CompileSendOneWord(bool two, unsigned opc1,
                                             CoprocReg CRn, CoprocReg CRm,
                                             unsigned opc2) override {
    // Corresponds to `coproc_moveto_Data_Memory_Barrier(0)` according
    // to the Ghidra or `mcr p15,0x0,lr,cr7,cr10,0x5` in the assembly
    if (!two && CRn == CoprocReg::C7 && opc1 == 0 && CRm == CoprocReg::C10 &&
        opc2 == 5) {
      // just return the address to be used as storage
      return &addr;
    }
    return CallbackOrAccessOneWord{};
  }

  // TODO
  std::optional<Callback> CompileInternalOperation(bool, unsigned, CoprocReg,
                                                   CoprocReg, CoprocReg,
                                                   unsigned) override {
    return std::nullopt;
  }
  CallbackOrAccessTwoWords CompileSendTwoWords(bool, unsigned,
                                               CoprocReg) override {
    return CallbackOrAccessTwoWords{};
  }
  CallbackOrAccessOneWord CompileGetOneWord(bool, unsigned, CoprocReg,
                                            CoprocReg, unsigned) override {
    return CallbackOrAccessOneWord{};
  }
  CallbackOrAccessTwoWords CompileGetTwoWords(bool, unsigned,
                                              CoprocReg) override {
    return CallbackOrAccessTwoWords{};
  }
  std::optional<Callback>
  CompileLoadWords(bool, bool, CoprocReg,
                   std::optional<std::uint8_t>) override {
    return std::nullopt;
  }
  std::optional<Callback>
  CompileStoreWords(bool, bool, CoprocReg,
                    std::optional<std::uint8_t>) override {
    return std::nullopt;
  }
};

class DynarmicWrapper {
  Environment env;
  std::unique_ptr<PortableInterpreter> interpreter;
#if !TOUCHHLE_PORTABLE_CPU
  std::unique_ptr<Dynarmic::A32::Jit> cpu;
  std::unique_ptr<Dynarmic::ExclusiveMonitor> mon;
  std::array<std::uint8_t *, Dynarmic::A32::UserConfig::NUM_PAGE_TABLE_ENTRIES>
      page_table;
#endif

public:
  DynarmicWrapper(void *direct_memory_access_ptr, size_t null_page_count) {
#if TOUCHHLE_PORTABLE_CPU
    if (direct_memory_access_ptr &&
        std::getenv("TOUCHHLE_DISABLE_PORTABLE_DIRECT_MEMORY") == nullptr) {
      env.configure_portable_direct_memory(direct_memory_access_ptr,
                                           null_page_count);
      std::fprintf(stderr,
                   "touchHLE portable CPU: direct guest memory enabled\n");
    } else {
      std::fprintf(stderr,
                   "touchHLE portable CPU: callback guest memory enabled\n");
    }
    interpreter = std::make_unique<PortableInterpreter>(env);
#else
    if (std::getenv("TOUCHHLE_USE_INTERPRETER") != nullptr) {
      // Mirror the iOS device configuration so Simulator/Mac measurements of
      // the portable interpreter are representative of the phone.
      if (direct_memory_access_ptr &&
          std::getenv("TOUCHHLE_DISABLE_PORTABLE_DIRECT_MEMORY") == nullptr) {
        env.configure_portable_direct_memory(direct_memory_access_ptr,
                                             null_page_count);
        std::fprintf(stderr,
                     "touchHLE portable CPU (forced): direct guest memory enabled\n");
      }
      interpreter = std::make_unique<PortableInterpreter>(env);
      return;
    }
    Dynarmic::A32::UserConfig user_config;
    user_config.callbacks = &env;
    user_config.coprocessors[15] = std::make_shared<ArmDynarmicCP15>();
    mon = std::make_unique<Dynarmic::ExclusiveMonitor>(1);
    user_config.global_monitor = mon.get();
    // TODO: only do this in debug builds? it's probably expensive
    user_config.check_halt_on_memory_access = true;
    if (direct_memory_access_ptr) {
      // Allow fast accesses to all pages other than the null page, which will
      // fall back to a memory callback, which will then abort execution.
      // TODO: Eventually we should use dynarmic's true fastmem mode, but that
      // requires using mmap/mprotect/etc on the host OS so we can still catch
      // null pointer accesses.
      page_table.fill((std::uint8_t *)direct_memory_access_ptr);
      // Note that the null page size is also defined in src/mem.rs.
      static_assert(1 << Dynarmic::A32::UserConfig::PAGE_BITS == 0x1000);

      if (null_page_count > page_table.size()) {
        printf("Too many null pages, %zu requested but maximum is %zu.",
               null_page_count, page_table.size());
        abort();
      }
      for (size_t i = 0; i < null_page_count; i++) {
        page_table[i] = nullptr;
      }
      user_config.page_table = &page_table;
      user_config.absolute_offset_page_table = true;
    }
    cpu = std::make_unique<Dynarmic::A32::Jit>(user_config);
    env.cpu = cpu.get();
#endif
  }

  const std::uint32_t *regs() const {
#if TOUCHHLE_PORTABLE_CPU
    return &interpreter->regs().front();
#else
    return interpreter ? &interpreter->regs().front() : &cpu->Regs().front();
#endif
  }
  std::uint32_t *regs() {
#if TOUCHHLE_PORTABLE_CPU
    return &interpreter->regs().front();
#else
    return interpreter ? &interpreter->regs().front() : &cpu->Regs().front();
#endif
  }

  std::uint32_t cpsr() const {
#if TOUCHHLE_PORTABLE_CPU
    return interpreter->cpsr();
#else
    return interpreter ? interpreter->cpsr() : cpu->Cpsr();
#endif
  }
  void set_cpsr(std::uint32_t cpsr) {
#if TOUCHHLE_PORTABLE_CPU
    interpreter->set_cpsr(cpsr);
#else
    if (interpreter) interpreter->set_cpsr(cpsr);
    else cpu->SetCpsr(cpsr);
#endif
  }

  void invalidate_cache_range(VAddr start, std::uint32_t size) {
#if TOUCHHLE_PORTABLE_CPU
    interpreter->invalidate_cache_range(start, size);
#else
    if (interpreter) interpreter->invalidate_cache_range(start, size);
    else cpu->InvalidateCacheRange(start, size);
#endif
  }

  void swap_context(touchHLE_DynarmicContext *context) {
#if TOUCHHLE_PORTABLE_CPU
    touchHLE_DynarmicContext tmp = {interpreter->regs(), interpreter->extregs(),
                                    interpreter->cpsr(), interpreter->fpscr()};
    interpreter->regs() = context->regs;
    interpreter->extregs() = context->extregs;
    interpreter->set_cpsr(context->cpsr);
    interpreter->set_fpscr(context->fpscr);
#else
    touchHLE_DynarmicContext tmp;
    if (interpreter) {
      tmp = {interpreter->regs(), interpreter->extregs(), interpreter->cpsr(),
             interpreter->fpscr()};
      interpreter->regs() = context->regs;
      interpreter->extregs() = context->extregs;
      interpreter->set_cpsr(context->cpsr);
      interpreter->set_fpscr(context->fpscr);
    } else {
      tmp = {cpu->Regs(), cpu->ExtRegs(), cpu->Cpsr(), cpu->Fpscr()};
      cpu->Regs() = context->regs;
      cpu->ExtRegs() = context->extregs;
      cpu->SetCpsr(context->cpsr);
      cpu->SetFpscr(context->fpscr);
    }
#endif
    *context = tmp;
  }

  std::int32_t run_or_step(touchHLE_Mem *mem, std::uint64_t *ticks) {
    env.mem = mem;
    Dynarmic::HaltReason hr;
    if (ticks) {
      env.ticks_remaining = *ticks;
#if TOUCHHLE_PORTABLE_CPU
      hr = interpreter->run(false);
#else
      hr = interpreter ? interpreter->run(false) : cpu->Run();
#endif
    } else {
#if TOUCHHLE_PORTABLE_CPU
      env.ticks_remaining = 1;
      hr = interpreter->run(true);
#else
      hr = interpreter ? interpreter->run(true) : cpu->Step();
#endif
    }
    std::int32_t res;
    if ((!hr && ticks) || (hr == Dynarmic::HaltReason::Step && !ticks)) {
      res = -1;
    } else if (Dynarmic::Has(hr, Dynarmic::HaltReason::MemoryAbort)) {
      res = -2;
    } else if (Dynarmic::Has(hr, HaltReasonUndefinedInstruction)) {
      res = -3;
    } else if (Dynarmic::Has(hr, HaltReasonBreakpoint)) {
      res = -4;
    } else if (Dynarmic::Has(hr, HaltReasonSvc)) {
      res = std::int32_t(env.halting_svc);
    } else {
      printf("unhandled halt reason %u\n", unsigned(hr));
      abort();
    }
    if (std::getenv("TOUCHHLE_TRACE_SOCKET_CPU") != nullptr) {
      const auto *r = regs();
      if (r[15] >= 0x1df00 && r[15] <= 0x1e140) {
        std::fprintf(stderr,
                     "TOUCHHLE_SOCKET_CPU pc=%08x r0=%08x r1=%08x r2=%08x "
                     "r3=%08x r4=%08x sp=%08x lr=%08x result=%d\n",
                     r[15], r[0], r[1], r[2], r[3], r[4], r[13], r[14], res);
      }
    }
    if (Dynarmic::Has(hr, HaltReasonSvc) &&
        std::getenv("TOUCHHLE_TRACE_CPU_BOUNDARIES") != nullptr) {
      static std::uint64_t boundary = 0;
      const auto *r = regs();
      if (boundary < 50000) {
        std::fprintf(
            stderr,
            "TOUCHHLE_CPU_BOUNDARY %llu svc=%d pc=%08x cpsr=%08x "
            "r0=%08x r1=%08x r2=%08x r3=%08x r4=%08x r5=%08x "
            "r6=%08x r7=%08x r8=%08x r9=%08x r10=%08x r11=%08x "
            "r12=%08x sp=%08x lr=%08x\n",
            static_cast<unsigned long long>(boundary), res, r[15], cpsr(),
            r[0], r[1], r[2], r[3], r[4], r[5], r[6], r[7], r[8], r[9],
            r[10], r[11], r[12], r[13], r[14]);
      }
      ++boundary;
    }
    env.mem = nullptr;
    if (ticks) {
      *ticks = env.ticks_remaining;
    }
    return res;
  }
};

extern "C" {

DynarmicWrapper *touchHLE_DynarmicWrapper_new(void *direct_memory_access_ptr,
                                              size_t null_page_count) {
  return new DynarmicWrapper(direct_memory_access_ptr, null_page_count);
}
void touchHLE_DynarmicWrapper_delete(DynarmicWrapper *cpu) { delete cpu; }

const std::uint32_t *
touchHLE_DynarmicWrapper_regs_const(const DynarmicWrapper *cpu) {
  return cpu->regs();
}
std::uint32_t *touchHLE_DynarmicWrapper_regs_mut(DynarmicWrapper *cpu) {
  return cpu->regs();
}

std::uint32_t touchHLE_DynarmicWrapper_cpsr(const DynarmicWrapper *cpu) {
  return cpu->cpsr();
}
void touchHLE_DynarmicWrapper_set_cpsr(DynarmicWrapper *cpu,
                                       std::uint32_t cpsr) {
  cpu->set_cpsr(cpsr);
}

void touchHLE_DynarmicWrapper_swap_context(DynarmicWrapper *cpu,
                                           touchHLE_DynarmicContext *context) {
  cpu->swap_context(context);
}

void touchHLE_DynarmicWrapper_invalidate_cache_range(DynarmicWrapper *cpu,
                                                     VAddr start,
                                                     std::uint32_t size) {
  cpu->invalidate_cache_range(start, size);
}

std::int32_t touchHLE_DynarmicWrapper_run_or_step(DynarmicWrapper *cpu,
                                                  touchHLE_Mem *mem,
                                                  std::uint64_t *ticks) {
  return cpu->run_or_step(mem, ticks);
}
}

} // namespace touchHLE::cpu
