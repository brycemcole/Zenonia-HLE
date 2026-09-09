use std::fmt;

use crate::combat::CombatRng;

pub const PTC_SHORT_LEN: usize = 51;
pub const PTC_EXTENDED_LEN: usize = 52;

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PtcFile {
    raw: Vec<u8>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum PtcVariant {
    Short,
    Extended,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum PtcScalar {
    U16,
    U32,
    Q16,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct PtcField {
    pub offset: usize,
    pub scalar: PtcScalar,
    pub value: u32,
}

impl PtcFile {
    pub fn parse(bytes: &[u8]) -> Result<Self, PtcError> {
        if bytes.len() != PTC_SHORT_LEN && bytes.len() != PTC_EXTENDED_LEN {
            return Err(PtcError::InvalidLength {
                expected: PTC_SHORT_LEN..=PTC_EXTENDED_LEN,
                actual: bytes.len(),
            });
        }
        Ok(Self {
            raw: bytes.to_vec(),
        })
    }

    pub fn variant(&self) -> PtcVariant {
        if self.raw.len() == PTC_EXTENDED_LEN {
            PtcVariant::Extended
        } else {
            PtcVariant::Short
        }
    }

    pub fn len(&self) -> usize {
        self.raw.len()
    }

    pub fn raw_bytes(&self) -> &[u8] {
        &self.raw
    }

    pub fn u16(&self, offset: usize) -> Option<u16> {
        if offset + 2 <= self.raw.len() {
            Some(u16::from_le_bytes(
                self.raw[offset..offset + 2].try_into().unwrap(),
            ))
        } else {
            None
        }
    }

    pub fn u32(&self, offset: usize) -> Option<u32> {
        if offset + 4 <= self.raw.len() {
            Some(u32::from_le_bytes(
                self.raw[offset..offset + 4].try_into().unwrap(),
            ))
        } else {
            None
        }
    }

    pub fn q16(&self, offset: usize) -> Option<f32> {
        self.u16(offset).map(|value| value as f32 / 65536.0)
    }

    pub fn fields(&self) -> Vec<PtcField> {
        let mut fields = Vec::new();
        for offset in [0usize, 2, 16, 18, 44, 46, 48, 50] {
            if let Some(value) = self.u16(offset) {
                fields.push(PtcField {
                    offset,
                    scalar: PtcScalar::U16,
                    value: u32::from(value),
                });
            }
        }
        for offset in [4usize, 8, 12, 20, 24, 28, 32, 36, 40] {
            if let Some(value) = self.u32(offset) {
                fields.push(PtcField {
                    offset,
                    scalar: PtcScalar::U32,
                    value,
                });
            }
        }
        fields.sort_by_key(|field| field.offset);
        fields
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PtcError {
    UnsupportedEmitterConfiguration,
    InvalidSharedPoolAvailability {
        available: usize,
        live: usize,
    },
    InvalidLength {
        expected: std::ops::RangeInclusive<usize>,
        actual: usize,
    },
}

impl fmt::Display for PtcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedEmitterConfiguration => write!(f, "only the recovered ptc001 emitter configuration is supported"),
            Self::InvalidSharedPoolAvailability { available, live } => write!(f, "shared particle pool has {available} free nodes and {live} emitter nodes, exceeding 400"),
            Self::InvalidLength { expected, actual } => {
                write!(f, "PTC length {actual} outside {expected:?}")
            }
        }
    }
}

impl std::error::Error for PtcError {}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Ptc001Particle {
    pub spawn_base: [i32; 2],
    pub position: [i32; 2],
    pub velocity: [i32; 2],
    pub intensity: i32,
    pub intensity_step: i32,
    pub remaining_lifetime: u16,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Ptc001Draw {
    pub resource: u16,
    pub piece: u16,
    pub bitmap: u16,
    pub position: [i32; 2],
    pub mode: u16,
    pub strength: i32,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Ptc001StepStatus {
    PoolUnavailable,
    Complete,
    SpawnFailed,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Ptc001Step {
    pub status: Ptc001StepStatus,
    pub requested: Option<u16>,
    pub spawned: usize,
    pub removed: usize,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Ptc001Emitter {
    center: [i16; 2],
    camera: [i16; 2],
    particles: Vec<Ptc001Particle>,
}

impl Ptc001Emitter {
    pub fn new(config: &PtcFile, center: [i16; 2]) -> Result<Self, PtcError> {
        let expected = [
            0x5a, 0, 4, 0, 0xc5, 0x20, 0, 0, 0x62, 0x10, 0, 0, 2, 0, 4, 0, 8, 0, 4, 0, 0, 0x80, 0,
            0, 0x33, 0x33, 0, 0, 0x9a, 0x19, 0, 0, 0x9a, 0x19, 0, 0, 6, 1, 0, 0, 0x83, 0, 0, 0, 0,
            4, 0, 8, 0x40, 0, 2,
        ];
        if config.raw_bytes()[..PTC_SHORT_LEN] != expected
            || config.raw_bytes().get(51).copied().unwrap_or(0) != 0
        {
            return Err(PtcError::UnsupportedEmitterConfiguration);
        }
        Ok(Self {
            center,
            camera: [0, 0],
            particles: Vec::new(),
        })
    }

    pub fn center(&self) -> [i16; 2] {
        self.center
    }

    pub fn particles(&self) -> &[Ptc001Particle] {
        &self.particles
    }

    pub fn eligible_step(
        &mut self,
        camera: [i16; 2],
        rng: &mut CombatRng,
        shared_pool_available: &mut usize,
    ) -> Result<Ptc001Step, PtcError> {
        if *shared_pool_available > 400 - self.particles.len() {
            return Err(PtcError::InvalidSharedPoolAvailability {
                available: *shared_pool_available,
                live: self.particles.len(),
            });
        }
        for axis in 0..2 {
            self.center[axis] = self.center[axis]
                .wrapping_sub(self.camera[axis])
                .wrapping_add(camera[axis]);
        }
        self.camera = camera;
        let before = self.particles.len();
        self.particles.retain_mut(|particle| {
            if particle.remaining_lifetime == 0 {
                return false;
            }
            for (axis, acceleration) in [262, 131].into_iter().enumerate() {
                particle.position[axis] =
                    particle.position[axis].wrapping_add(particle.velocity[axis]);
                particle.velocity[axis] = particle.velocity[axis].wrapping_add(acceleration);
            }
            particle.intensity = particle.intensity.wrapping_add(particle.intensity_step);
            particle.remaining_lifetime = particle.remaining_lifetime.wrapping_sub(1);
            true
        });
        let removed = before - self.particles.len();
        *shared_pool_available += removed;
        let mut result = Ptc001Step {
            status: Ptc001StepStatus::PoolUnavailable,
            requested: None,
            spawned: 0,
            removed,
        };
        if *shared_pool_available == 0 {
            return Ok(result);
        }
        let requested = rng.roll(5) as u16;
        result.requested = Some(requested);
        result.status = Ptc001StepStatus::Complete;
        for _ in 0..requested {
            if self.particles.len() == 64 || *shared_pool_available == 0 {
                result.status = Ptc001StepStatus::SpawnFailed;
                break;
            }
            let position = [
                (rng.roll(1025) - 512).wrapping_shl(7),
                (rng.roll(2049) - 1024).wrapping_shl(7),
            ];
            let angle_index = rng.roll(5) as usize;
            let speed = 6292 + rng.roll(4195);
            let cosine: i32 = [2287, 1143, 0, -1143, -2287][angle_index];
            let sine: i32 = [65496, 65526, 65536, 65526, 65496][angle_index];
            let intensity = 26215 + rng.roll(13108);
            let target = 3277 + rng.roll(6555);
            let _probe = 6 + rng.roll(5);
            let lifetime = 6 + rng.roll(5);
            self.particles.insert(
                0,
                Ptc001Particle {
                    spawn_base: self.center.map(i32::from),
                    position,
                    velocity: [
                        cosine.wrapping_mul(speed) >> 16,
                        sine.wrapping_mul(speed) >> 16,
                    ],
                    intensity,
                    intensity_step: target.wrapping_sub(intensity) / lifetime,
                    remaining_lifetime: lifetime as u16,
                },
            );
            *shared_pool_available -= 1;
            result.spawned += 1;
        }
        Ok(result)
    }

    pub fn draw_records(&self) -> Vec<Ptc001Draw> {
        self.draw_records_at(self.camera)
    }

    pub fn draw_records_at(&self, camera: [i16; 2]) -> Vec<Ptc001Draw> {
        self.particles
            .iter()
            .map(|particle| {
                let piece = particle.remaining_lifetime % 3;
                let offset = [[-1, -7], [0, -6], [0, -2]][usize::from(piece)];
                let position = std::array::from_fn(|axis| {
                    particle.spawn_base[axis]
                        .wrapping_add(particle.position[axis] >> 9)
                .wrapping_sub(i32::from(camera[axis]))
                        .wrapping_add(offset[axis])
                });
                Ptc001Draw {
                    resource: 8,
                    piece,
                    bitmap: 40 + piece,
                    position,
                    mode: 2,
                    strength: particle.intensity >> 8,
                }
            })
            .collect()
    }
}
