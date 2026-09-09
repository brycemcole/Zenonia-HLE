> Historical planning document. For current status and portable contributor instructions, see [the public roadmap](../docs/NATIVE-ROADMAP.md).

# Zenonia 3 script VM

The native port decodes the original script containers and runs their observed
command stream through a host interface. The complete frequency report is in
[`diagnostics/script-opcode-report.md`](diagnostics/script-opcode-report.md).

## Binary evidence

The local armv7 symbol and disassembly artifacts identify these relevant
addresses:

| Address | Symbol or string | Use |
| ---: | --- | --- |
| `0x50fa0` | `CMvScript::Prepare` | lifecycle entry; returns success |
| `0x50fa4` | `CMvScript::Release` | lifecycle exit; returns success |
| `0x50fa8` | `CMvScript::Process(sScript*)` | returns `[sScript + 0x10]`; the shipped binary has no opcode switch |
| `0x5b85c` | `CMvGameScriptMgr::IsSkipAble` | script skip policy hook |
| `0x48df8` | `CMvTalkBoxEffect::DoLoad` | talk-box load hook |
| `0x9d528` | `sScript::~sScript` | owns the decoded command buffer |
| `0x1586e8` | `script/call/%03d.zt1` | call-script path format |
| `0x158700` | `script/map/%03d_%03d.zt1` | map-script path format |
| `0x15871c` | `script/com/%03d.zt1` | common-script path format |
| `0x158730` | `script/quest/%03d_%c.zt1` | quest-script path format |
| `0x158770` | `output_dlg.zt1` | indexed dialogue path |

The `CMvScript::Process` result is important: names for the commands cannot be
claimed as a recovered C++ switch from this binary. The table uses evidence
from the command grammar, operand shape, cross-file frequency, and the
dialogue-reference invariants. `show_dialogue`, the container layout, and the
host event decoder are direct data-backed behavior; the remaining names are
stable host-facing labels until a non-stub game-script implementation is
recovered.

## Container layout

Every command script is a `ZT1` zlib container. Its expanded bytes are a
little-endian `u32` stream:

```text
u32 command_count
repeat command_count times:
    u32 opcode
    u32 operand_count
    repeat operand_count times:
        u32 operand_kind
        u32 operand_value
```

The parser requires the command count and the complete stream to agree. It
does not guess a fixed record width. This is why the 84-command map sample has
402 words after its count while the 16-command common sample has 80.

`output_dlg.dlg` is the raw form of the same indexed string table. The first
word is `3563`, followed by 3563 absolute offsets. `output_dlg.zt1` expands to
the same header shape and also contains 3563 entries. Operand kind `1` with a
value in `[0x10000, 0x10000 + 3563)` resolves to a dialogue index; `!N` and
`!C` are display markup, not part of the visible text.

## Host interface

`ScriptInterpreter` exposes these host operations:

- dialogue text from opcode `29` and the actor-bearing form `76`;
- actor movement from the coordinate-shaped forms `31`, `32`, and `68`;
- waits from the observed timing forms;
- four-operand fades from opcode `22`;
- sound/music identifiers from opcodes `23` and `24`;
- branch callbacks for the condition/state family, with safe sequential
  execution when the host does not choose a jump.

`RecordingHost` turns those operations into a deterministic event timeline.
The C ABI in `include/zenonia3_native_core.h` exposes that timeline to the
native UIKit target without embedding the copyrighted asset data in source.

## Coverage

The local payload contains 377 command scripts: 63 map, 272 quest, 29 call,
and 13 common. All 30,407 commands parse, covering 58 distinct opcodes, and
the committed report records an explicit unknown-opcode count of zero. The
tests use real representatives from every directory and resolve text from
both dialogue containers.
