use std::{rc::Rc, time::Duration};

use ash::vk;

use crate::{Result, gpu::Gpu};

pub struct GraphicsTimer {
    gpu: Rc<Gpu>,
    timestamp_queries: vk::QueryPool,
    valid_bits: u32,
    nanoseconds_per_tick: f32,
}

impl GraphicsTimer {
    pub fn new(gpu: &Rc<Gpu>) -> Result<Option<Self>> {
        let valid_bits = gpu.timestamp_valid_bits();
        if valid_bits == 0 {
            return Ok(None);
        }
        let timestamp_queries = unsafe {
            gpu.device.create_query_pool(
                &vk::QueryPoolCreateInfo::default()
                    .query_type(vk::QueryType::TIMESTAMP)
                    .query_count(2),
                None,
            )?
        };
        Ok(Some(Self {
            gpu: gpu.clone(),
            timestamp_queries,
            valid_bits,
            nanoseconds_per_tick: gpu.limits().timestamp_period,
        }))
    }

    pub fn start(&self, commands: vk::CommandBuffer) {
        unsafe {
            self.gpu
                .device
                .cmd_reset_query_pool(commands, self.timestamp_queries, 0, 2)
        };
        self.write_timestamp(commands, 0);
    }

    pub fn stop(&self, commands: vk::CommandBuffer) {
        self.write_timestamp(commands, 1);
    }

    fn write_timestamp(&self, commands: vk::CommandBuffer, query: u32) {
        // why: a Vulkan timestamp should wait for earlier work, but KosmicKrisp's needs a barrier.
        let after_earlier_work = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
        let device = &self.gpu.device;
        unsafe {
            device.cmd_pipeline_barrier2(
                commands,
                &vk::DependencyInfo::default().memory_barriers(&after_earlier_work),
            );
            device.cmd_write_timestamp2(
                commands,
                vk::PipelineStageFlags2::ALL_COMMANDS,
                self.timestamp_queries,
                query,
            );
        }
    }

    pub fn read(&self, longest_possible: Duration) -> Result<Option<Duration>> {
        let mut ticks = [0; 2];
        let read = unsafe {
            self.gpu.device.get_query_pool_results(
                self.timestamp_queries,
                0,
                &mut ticks,
                vk::QueryResultFlags::TYPE_64,
            )
        };
        match read {
            Err(vk::Result::NOT_READY) => Ok(None),
            read => {
                read?;
                Ok(
                    time_between(ticks, self.valid_bits, self.nanoseconds_per_tick)
                        .filter(|&time| time <= longest_possible),
                )
            }
        }
    }
}

impl Drop for GraphicsTimer {
    fn drop(&mut self) {
        unsafe {
            self.gpu
                .device
                .destroy_query_pool(self.timestamp_queries, None);
        }
    }
}

fn time_between(
    [start, end]: [u64; 2],
    valid_bits: u32,
    nanoseconds_per_tick: f32,
) -> Option<Duration> {
    let clock_length = 1_i128 << valid_bits;
    let ticks = (i128::from(end) - i128::from(start)).rem_euclid(clock_length);
    let went_back = ticks >= clock_length / 2;
    if start == 0 || end == 0 || went_back {
        return None;
    }
    let nanoseconds = (ticks as f64 * f64::from(nanoseconds_per_tick)) as u64;
    (nanoseconds > 0).then_some(Duration::from_nanos(nanoseconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_ticks_into_time() {
        let microsecond = Some(Duration::from_micros(1));
        assert_eq!(time_between([5, 1005], 64, 1.0), microsecond);
        assert_eq!(time_between([5, 30], 64, 40.0), microsecond);
        let just_before_the_clock_starts_again = (1 << 36) - 10;
        assert_eq!(
            time_between([just_before_the_clock_starts_again, 990], 36, 1.0),
            microsecond
        );
    }

    #[test]
    fn no_ticks_or_a_clock_without_a_speed_is_no_time() {
        assert_eq!(time_between([0, 0], 64, 1.0), None);
        assert_eq!(time_between([7, 7], 64, 40.0), None);
        assert_eq!(time_between([5, 1005], 64, 0.0), None);
    }

    #[test]
    fn a_zero_reading_or_an_end_before_the_start_is_no_time() {
        for valid_bits in [36, 64] {
            for ticks in [[0, 1005], [(1 << 36) - 1000, 0], [1005, 5]] {
                assert_eq!(time_between(ticks, valid_bits, 1.0), None, "{ticks:?}");
            }
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_time_longer_than_it_can_have_taken_is_no_time() {
        use crate::gpu::Vulkan;

        let gpu = Gpu::new(Vulkan::new(&Default::default(), &[]).unwrap(), None).unwrap();
        let timer = GraphicsTimer::new(&gpu).unwrap().unwrap();
        gpu.run_commands(|commands| {
            timer.start(commands);
            timer.stop(commands);
        })
        .unwrap();
        assert!(timer.read(Duration::MAX).unwrap().is_some());
        assert_eq!(timer.read(Duration::ZERO).unwrap(), None);
    }
}
