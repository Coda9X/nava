/// Real-time speech preprocessing DSP chain optimized for TinyASR:
/// Input -> High-Pass Filter (~100 Hz) -> Noise Gate -> Gain / Voice Boost -> Soft Compressor / Limiter
#[derive(Debug, Clone, Copy)]
pub struct MicDspParams {
    pub gain: f32,
    pub boost_enabled: bool,
    pub hpf_enabled: bool,
    pub noise_gate: f32,
    pub compressor_enabled: bool,
}

impl Default for MicDspParams {
    fn default() -> Self {
        Self {
            gain: 1.0,
            boost_enabled: false,
            hpf_enabled: true,
            noise_gate: 0.0,
            compressor_enabled: true,
        }
    }
}

pub struct MicDspChain {
    sample_rate: f32,
    hpf_prev_in: f32,
    hpf_prev_out: f32,
    gate_env: f32,
    gate_gain: f32,
    comp_env: f32,
}

impl MicDspChain {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: sample_rate.max(8_000) as f32,
            hpf_prev_in: 0.0,
            hpf_prev_out: 0.0,
            gate_env: 0.0,
            gate_gain: 1.0,
            comp_env: 0.0,
        }
    }

    pub fn process_in_place(&mut self, samples: &mut [f32], params: MicDspParams) {
        if samples.is_empty() {
            return;
        }

        let safe_gain = if params.gain.is_finite() {
            params.gain.clamp(0.5, 3.0)
        } else {
            1.0
        };
        let boost_mul = if params.boost_enabled { 2.0 } else { 1.0 }; // +6 dB
        let total_gain = (safe_gain * boost_mul).min(4.0);
        let gate_thresh = if params.noise_gate.is_finite() {
            params.noise_gate.clamp(0.0, 0.15)
        } else {
            0.0
        };

        // One-pole HPF at ~100 Hz (cuts rumble, AC hum, wind, desk bumps).
        let cutoff = 100.0f32;
        let dt = 1.0 / self.sample_rate;
        let rc = 1.0 / (2.0 * std::f32::consts::PI * cutoff);
        let hpf_alpha = rc / (rc + dt);

        // Smooth envelope constants for gate & compressor.
        let gate_atk = (-1.0 / (0.008 * self.sample_rate)).exp();
        let gate_rel = (-1.0 / (0.120 * self.sample_rate)).exp();
        let comp_atk = (-1.0 / (0.010 * self.sample_rate)).exp();
        let comp_rel = (-1.0 / (0.100 * self.sample_rate)).exp();

        const COMP_THRESH: f32 = 0.55;
        const COMP_RATIO: f32 = 2.5;
        const KNEE: f32 = 0.72;
        const SPAN: f32 = 0.28;

        for sample in samples.iter_mut() {
            let mut x = *sample;

            // 1. High-Pass Filter (~100 Hz)
            if params.hpf_enabled {
                let y = hpf_alpha * (self.hpf_prev_out + x - self.hpf_prev_in);
                self.hpf_prev_in = x;
                self.hpf_prev_out = y;
                x = y;
            }

            // 2. Noise Gate / gentle expander
            if gate_thresh > 0.001 {
                let abs_x = x.abs();
                let coeff = if abs_x > self.gate_env {
                    gate_atk
                } else {
                    gate_rel
                };
                self.gate_env = coeff * self.gate_env + (1.0 - coeff) * abs_x;
                let target_g = if self.gate_env >= gate_thresh {
                    1.0
                } else {
                    (self.gate_env / gate_thresh).powi(2).clamp(0.05, 1.0)
                };
                self.gate_gain = 0.92 * self.gate_gain + 0.08 * target_g;
                x *= self.gate_gain;
            }

            // 3. Gain + Voice Boost
            x *= total_gain;

            // 4. Soft Compressor (2.5:1)
            if params.compressor_enabled {
                let abs_x = x.abs();
                let coeff = if abs_x > self.comp_env {
                    comp_atk
                } else {
                    comp_rel
                };
                self.comp_env = coeff * self.comp_env + (1.0 - coeff) * abs_x;
                if self.comp_env > COMP_THRESH {
                    let over = self.comp_env - COMP_THRESH;
                    let compressed = COMP_THRESH + over / COMP_RATIO;
                    x *= compressed / self.comp_env.max(1e-6);
                }
            }

            // 5. Soft-knee tanh limiter
            let abs = x.abs();
            *sample = if abs <= KNEE {
                x
            } else {
                let excess = (abs - KNEE) / SPAN;
                (KNEE + SPAN * excess.tanh()).copysign(x)
            };
        }
    }
}

#[allow(dead_code)]
pub fn apply_gain_soft_clip(samples: &mut [f32], gain: f32) {
    let mut chain = MicDspChain::new(48_000);
    chain.process_in_place(
        samples,
        MicDspParams {
            gain,
            boost_enabled: false,
            hpf_enabled: false,
            noise_gate: 0.0,
            compressor_enabled: false,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_clips_gain_within_bounds() {
        let mut unity = vec![-0.5, 0.0, 0.5];
        apply_gain_soft_clip(&mut unity, 1.0);
        assert_eq!(unity, vec![-0.5, 0.0, 0.5]);

        let mut hot = vec![-0.9, -0.4, 0.4, 0.9];
        apply_gain_soft_clip(&mut hot, 3.0);
        for s in hot {
            assert!(s >= -1.0 && s <= 1.0);
        }
    }

    #[test]
    fn dsp_chain_attenuates_noise_floor_and_bounds_boost() {
        let mut chain = MicDspChain::new(48_000);
        let mut quiet = vec![0.004; 512];
        chain.process_in_place(
            &mut quiet,
            MicDspParams {
                gain: 1.0,
                boost_enabled: false,
                hpf_enabled: true,
                noise_gate: 0.05,
                compressor_enabled: true,
            },
        );
        assert!(quiet.last().unwrap().abs() < 0.002);

        let mut loud = vec![0.8; 128];
        chain.process_in_place(
            &mut loud,
            MicDspParams {
                gain: 3.0,
                boost_enabled: true,
                hpf_enabled: false,
                noise_gate: 0.0,
                compressor_enabled: true,
            },
        );
        for s in loud {
            assert!(s.abs() <= 1.0);
        }
    }
}
