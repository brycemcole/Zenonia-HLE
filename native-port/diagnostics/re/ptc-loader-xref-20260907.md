# PTC loader evidence (bounded pass, 2026-09-07)

Scope: locate the PTC loader and prove per-field semantics from the original
binary. This pass bounded the xref hunt; field semantics remain unproven.

## Corpus (verified)

- 56 files in the retail payload ptc/ directory: 000..043 are 51 bytes,
  044..055 are 52 bytes (44 x 51 + 12 x 52).
- ptcimg.pzx (4,994 bytes) sits in the same directory.

## Binary artifacts (full binary,
build/evidence/guest-package/Payload/zenonia3.app/zenonia3,
sha256 1c06b4267ee65fd6ffc6c6cd05f9750d38bb5ee9e0c7a2534d1075d6f72da1fe)

- The format string ptc/%03d.ptc appears at file offsets 0x156d20 and 0x39dd20.
- ptc/ptcimg.pzx and the table name XlsParticle confirm the shared texture and
  config-table join.
- Literal-pool words equal to 0x156d20 exist at 0x181908 and 0x19c460.
- No Thumb LDR-literal (T1/T2), ARM LDR pc-relative, or movw/movt pair within
  0x30a0..0x3c0000 resolves to either pool word. The loader either reaches the
  string through a base-plus-offset pattern, from code outside the scanned
  range, or through the relocated 0x39dd20 copy.

## Symbols (z3-armv7.nm, original-image VAs)

- CGsParticleMgrEx ctor 0x3b508, dtors 0x3b860/0x3b90c/0x3b9b0.
- CGsSingleton<CGsParticleMgrEx>::ms_pSingleton at 0x21bac0.
- CMvMapObjectCollection::GetCollectionParticleType(int) at 0x717d4.
- The diagnostics slices (z3-armv7.thin / z3-armv7-slice.raw, 2,375,648 bytes)
  are __TEXT excerpts with VAs equal to file offsets; the cstrings/relocs lists
  use original-image VAs that do NOT match offsets inside those slices.

## Data observations (retail corpus)

- 000.ptc u32 slots hold Q16 fixed-point values 0.95, 0.1, 0.2, 0.14 at
  offsets 20/24/28/32; 043.ptc holds 0.7 and 0.2 at 20/24. Negative-looking
  words (0xffffff3c) appear at offset 40, so at least one slot is signed.
- 043.ptc (51 B) and 044.ptc (52 B) are byte-identical from offset 2 through
  50 except the first u16 (0x0000 vs 0x010e); the 52nd byte is 0x00 for 044.

## XlsParticle join

- data/XlsParticle.zt1 has 84 rows x 5 bytes (5 x u8 columns, tables.rs) while
  only 56 PTC files exist, so not every particle-table row has a record file.

## Unresolved

- The loader function address and each field's gameplay semantics.
- Role of the appended 52nd byte and of byte 50 (0x01/0x02 in samples).
- Next step: disassemble around CGsParticleMgrEx methods reachable from
  GetCollectionParticleType (0x717d4) call sites instead of string xrefs.


## ptc001/group4 runtime recipe closed (2026-09-08)

Read-only source/binary investigation; only this existing evidence file appended. Checked `src/ptc.rs` and `tests/ptc.rs` first: they preserve the56 records, lengths/raw scalar access and sample fractional bit patterns; they do not implement emitter simulation. The earlier field guesses and thin-image offset claim above are superseded for this trace: `disasm-thumb-range.py` maps original VAs through Mach-O sections, with these text offsets=VA-0x1000. Sources also include the map4 particle section in `quest-progression-evidence.md`, `original-frame-scheduler-20260907.md`, fresh Thumb disassembly, `otool -Iv`, and retail `ptc/001.ptc` SHA256 f4d1b915c781847ad6b6fa58d72ce95eb23539172ccdf807e6205dde7b8aa26f. No BGIce/weather trace, engine/code edits, runtime, saves, or device activity.

### Creation and configuration

The existing join is confirmed: map4 XlsMap col11=3 -> XlsParticle row3 (01 08 ff 00 ff) -> definition1 and ptcimg PZF resource8.6b360 clears all managed emitters; mask1 and Graphics+8>1 create group4 through6b3e8->aa8ac->b23cc. Initial emitter center is(width/2,(display+3c+display+4c)/2), signed-half arithmetic; do not substitute a guessed map tile position. The exact aa8ac trailing arguments are(-1,-1,1,1,1,1,-1): orientation/default, capacity/default, recycle1, coordinate flag1, follow flag1, companion lookup1, resource/default. aa990..aa9e0 attempts companion metadata lookup, but row3 col2=-1 prevents a second emitter. No initial burst or RNG call occurs in this constructor path.

b224c..b227c copies52 config bytes, then stores capacity argument at+30, resource8 at+42, recycle flag at+44. Loader9c6a8..9c72c zero-pads byte51 for this51-byte definition. b2408..b2424 uses config+30 when capacity=-1. b1bf8 clears counters/list/coordinate history, status+58=0, auto-delete+54=1. b2458..b2498 sets center+46/+48, flags+52/+53. Group enabled byte manager+14[group]=1; at most64 emitters per group (b23f6..b23fa). App initialization3b168..3b178 invokes b2684 with400 shared particle nodes and6 groups; b24ec allocates nodes with42-byte stride. This is a shared pool across all groups, not400 ice particles.

| Config offset | Type | ptc001 value | Proven use |
| --- | --- | ---: | --- |
| +00 | i16 | 90 | direction degrees, midpoint |
| +02 | i16 | 4 | direction random span |
| +04 | i32 | 8389 | speed midpoint in particle position units/update |
| +08 | i32 | 4194 | speed random span |
| +0c | u16 | 2 | requested spawn count midpoint per update |
| +0e | u16 | 4 | requested spawn count random span |
| +10 | u16 | 8 | lifetime midpoint, updates |
| +12 | u16 | 4 | lifetime random span |
| +14 | i32 | 32768 | initial intensity midpoint |
| +18 | i32 | 13107 | initial intensity random span |
| +1c | i32 | 6554 | target intensity midpoint |
| +20 | i32 | 6554 | target intensity random span |
| +24 | i32 | 262 | x acceleration per update |
| +28 | i32 | 131 | y acceleration per update |
| +2c | i16 | 1024 | x spawn span, quarter-pixel units |
| +2e | i16 | 2048 | y spawn span, quarter-pixel units |
| +30 | u16 | 64 | particle capacity for this emitter |
| +32 | u8 | 2 | additive RGB565 draw operation |
| +33 | u8 | 0 padded | reverse/preintegration mode; normal path0 here |

The old fields() u32 at12 actually contains TWO u16 spawn fields. The old q16 sample tests are bit-pattern checks, not proof that position/speed use65536 units/pixel. Draw b2700/b273c uses arithmetic >>9, so position and velocity use512 units/pixel. Intensity draw uses arithmetic >>8. Preserve integer arithmetic and the recovered lookup table rather than floats.

### Spawn, RNG, and ordering

Define R(n) exactly as bba0c: if signed n<=0, return0 without consuming RNG. Otherwise shared global state atVA30405c becomes wrapping_u32(state*214013+2531011); return ((state>>16)&0x7fff)%n. Bounds are exclusive; R(1) still consumes a draw. This is the game's shared generator, not a local emitter RNG. Startup seed and other systems' preceding RNG consumption were not reconstructed; inject/share the current state for parity rather than assert a fixed seed or reseed on map entry.

Each successful b27f8 spawn first checks emitter+40<capacity and a free shared node. If either fails, return0 with NO per-particle RNG calls. It pops the free-list head, inserts at emitter live-list HEAD, then performs these calls in EXACT order (b286a..b29fe):

1. px=(R(1025)-512)<<7.
2. py=(R(2049)-1024)<<7.
3. angle=88+R(5).
4. speed=6292+R(4195).
5. intensity=26215+R(13108).
6. target=3277+R(6555).
7. probe=6+R(5).
8. lifetime=6+R(5), because probe is always>0 for001. The general branch uses lifetime1 if probe<=0 and skips this second lifetime roll. NEVER reuse probe as lifetime.

Capture spawnBaseX/Y from signed16 emitter+46/+48 into particle i32+08/+0c. Set vx=wrapping_i32(cosQ16(angle)*speed) arithmetic>>16 and vy=wrapping_i32(sinQ16(angle)*speed) arithmetic>>16. afdb4 computes cos(a)=sin(90-a), afd74 reflects/signs quadrants; table at16e55c contains u16 sine values0..89 with sin90 special65536. For angles88,89,90,91,92, exact cos values are2287,1143,0,-1143,-2287; sin values65496,65526,65536,65526,65496. Thus no runtime trigonometry or extra RNG is required for001. Positive y is downward. Set intensityStep=trunc_toward_zero((target-intensity)/lifetime), using signed division1422f0. Increment emitter u16+40. Fresh particles are NOT moved/aged on their spawn update.

Particle node fields: previous pointer+00, next pointer+04, spawn base i32+08/+0c, relative position i32+10/+14, velocity i32+18/+1c, intensity i32+20, intensity step i32+24, remaining lifetime u16+28. Every arithmetic update wraps at its original stored width. Config byte+33=0 avoids the reverse branch and lifetime-based spawn preintegration; do not apply either to001.

### Exact update clock and lifecycle

GameState callback registration52990..5299c (alternate529f0..529fc) links52b89 into update list+1c. Exported CMvGameState::Update534e0 invokes that list through5346c.52b88 first skips the normal update when the system singleton field+1978 is nonzero (53b34); after562ec it also skips when Graphics byte+4c!=0 (52bb4..52bc2). Otherwise52bf0 updates the map, then52bfc..52c06 passes signed16 world+f2/+f4 to particle manager b2c18. This is one particle step per eligible ORIGINAL GAME UPDATE, not per CADisplayLink/render and not a millisecond duration inside PTC. Apply the existing option-derived game clock (benchmark35ms, default options41ms; see original-frame-scheduler note), and freeze simulation/RNG on skipped updates. Do not invent an emitter-specific timing field or catch-up loop here.

b2c18 updates groups0..5 in ascending order. b2bbc processes only enabled byte==1 and traverses each group's emitter array in order, preserving shared RNG order; b2aec performs, in order:

- If emitter+53!=0, centerX=s16(centerX-oldCameraX+cameraX), similarlyY. For this map it is1. If +52!=0 compute derived+4e/+50=center-camera, else center; store current camera at+4a/+4c. Map4 has both flags1. The camera pair here is exactly the passed world+f2/+f4; its generation is outside this side task. Preserve this recurrence instead of guessing whether those inputs are deltas.
- Walk current live list newest-first, saving next before mutation. If remaining==0 at entry, unlink and return node to shared free-list HEAD; decrement emitter+40 when recycle+44!=0 (true here). Otherwise normal b1dd2..b1ec4 does px+=vx; py+=vy; vx+=262; vy+=131; intensity+=intensityStep; remaining-=1, in that order. No RNG, position culling, or intensity clamp occurs in this step. A particle decremented to0 remains on the drawable list until NEXT update.
- If no shared free node remains, stop without a spawn-count RNG draw. Otherwise request N=2-(4>>1)+R(5)=R(5), at b2b88..b2b98. Attempt N spawns sequentially, stopping on the first failure. Successful spawns go to list head, so the last generated particle draws first. There is no accumulator, interval countdown, or guaranteed spawn every update. When capacity is already64 but a shared free node exists, the count draw still occurs; the first attempted spawn then rejects before its eight calls.

With available capacity/pool and no other emitter interleaving, an update consumes exactly1+8*N RNG draws. Existing death/movement and drawing consume none. Pool exhaustion suppresses the count draw; failure after some successful spawns keeps only their consumed draws. Status+58 outcomes are0 pool unavailable,1 requested loop completed (including N=0),2 spawn failed,3 no live nodes but nonzero count. The latter terminates finite/nonrecycling emitters; manager auto-deletes only status3 with+54!=0. For continuously recycled001, zero live nodes imply count0, so it can emit again. Capacity64 is concurrent occupancy here, not a64-particle total budget.

### Draw recipe and reproducible check

Group4 draw52034 calls b27a8 with sort flag0, retaining emitter/list order; rendering is separate from update. b26ac selects piece remainingLifetime%3 through142528 (integer remainder) and b90dc, then draws that SINGLE bitmap with its PZF piece offset. Resource8 pieces/images are40(-1,-7),41(0,-6),42(0,-2). Destination is spawnBaseX+(px arithmetic>>9)-currentCameraX+pieceDX, and likewiseY. Capture spawn base when spawning; do not drag existing nodes along with the emitter center on later camera changes. New emitter center follows the camera recurrence, while earlier spawn bases remain unchanged. Pixel operation is2, strength=intensity arithmetic>>8, last argument0 (b2766..b2782). Preserve original additive per-channel saturation and transparent source skips. No draw-time RNG or update occurs. A freshly spawned lifetime L gives frames L%3,(L-1)%3,...,0%3 across L+1 draw opportunities if each eligible update is followed by drawing; the next update removes it. Repeated renders without update repeat the same phase.

Arithmetic fixture only, NOT the original startup seed: isolated shared-state1, empty emitter/pool available, camera0. First R(5)=1. Eight subsequent outputs with bounds are(1025,17),(2049,187),(5,0),(4195,2389),(13108,2616),(6555,4923),(5,3),(5,2). Spawn state px=-63360,py=-107136,angle88,speed8681,vx302,vy8675,intensity28831,target8200,discarded probe9,lifetime8,step-2578; final RNG state0x69521988. Initial bitmap is42, strength112, position center+(-124,-212) including piece(0,-2). Next update BEFORE spawning: px=-63058,py=-98461,vx564,vy8806,intensity26253,remaining7; selected bitmap41, strength102. These values were independently calculated from the decoded table/instructions in a read-only script; no original runtime execution is claimed.

Local001/group4 recipe is sufficient to implement. Full-scene deterministic parity additionally requires the shared RNG state/other groups' consumption, shared400-node availability, actual game update gates, and the parent's camera inputs. Those must not be replaced by a hardcoded local seed, wall-clock spawning, arbitrary blue-pixel jitter, or BGIce behavior.
