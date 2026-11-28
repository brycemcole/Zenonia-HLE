#pragma once

#include <array>
#include <cstdint>
#include <memory>

#include "dynarmic/interface/A32/config.h"
#include "dynarmic/interface/halt_reason.h"

namespace touchHLE::cpu {

class PortableInterpreterHost : public Dynarmic::A32::UserCallbacks {
public:
  virtual Dynarmic::HaltReason pending_halt_reason() const = 0;
  virtual const Dynarmic::HaltReason &pending_halt_reason_ref() const = 0;
  virtual void clear_pending_halt_reason() = 0;
  virtual std::uint8_t *portable_direct_memory() const { return nullptr; }
  virtual std::uint64_t portable_direct_memory_null_segment_size() const {
    return 0;
  }
};

// A deliberately small, JIT-free A32 backend for iOS. It reuses Dynarmic's
// decoder and IR translator, but evaluates the translated IR as ordinary C++.
// This keeps every executed host instruction inside the signed application.
class PortableInterpreter final {
public:
  explicit PortableInterpreter(PortableInterpreterHost &host);
  ~PortableInterpreter();

  PortableInterpreter(const PortableInterpreter &) = delete;
  PortableInterpreter &operator=(const PortableInterpreter &) = delete;

  std::array<std::uint32_t, 16> &regs();
  const std::array<std::uint32_t, 16> &regs() const;
  std::array<std::uint32_t, 64> &extregs();
  const std::array<std::uint32_t, 64> &extregs() const;

  std::uint32_t cpsr() const;
  void set_cpsr(std::uint32_t value);
  std::uint32_t fpscr() const;
  void set_fpscr(std::uint32_t value);

  void invalidate_cache_range(std::uint32_t start, std::uint32_t size);
  Dynarmic::HaltReason run(bool single_step);

private:
  struct Impl;
  std::unique_ptr<Impl> impl;
};

} // namespace touchHLE::cpu
