use std::{ffi::c_void, sync::Mutex};

use ash::{ext, vk};

use crate::Result;

const VULKAN_LIBRARY: &str = if cfg!(target_os = "macos") {
    "/usr/local/lib/libvulkan.dylib"
} else {
    "libvulkan.so.1"
};
const NO_DRIVER: &str = if cfg!(target_os = "macos") {
    "The KosmicKrisp graphics driver is missing. It needs an Apple chip and macOS 26 or later. \
     Run ./setup.sh to fix this."
} else {
    "No graphics driver here supports Vulkan 1.3. Run ./setup.sh to fix this."
};

pub struct Gpu<'a> {
    instance: &'a ash::Instance,
    physical: vk::PhysicalDevice,
    pub device: &'a ash::Device,
    queue_family: u32,
    pub driver: String,
}

pub fn with_gpu<T>(work: impl FnOnce(&Gpu) -> Result<T>) -> Result<T> {
    let messages = Mutex::new(Vec::new());
    let result = with_instance(&messages, work);
    let mut messages = messages.into_inner()?;
    if messages.is_empty() {
        return result;
    }
    if let Err(error) = result {
        messages.insert(0, error.to_string());
    }
    Err(messages.join("\n").into())
}

fn with_instance<T>(
    messages: &Mutex<Vec<String>>,
    work: impl FnOnce(&Gpu) -> Result<T>,
) -> Result<T> {
    let (layers, extensions): (&[_], &[_]) = if cfg!(debug_assertions) {
        (
            &[c"VK_LAYER_KHRONOS_validation".as_ptr()],
            &[
                ext::debug_utils::NAME.as_ptr(),
                ext::validation_features::NAME.as_ptr(),
            ],
        )
    } else {
        (&[], &[ext::debug_utils::NAME.as_ptr()])
    };
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
    let mut listener = vk::DebugUtilsMessengerCreateInfoEXT::default()
        .message_severity(
            vk::DebugUtilsMessageSeverityFlagsEXT::WARNING
                | vk::DebugUtilsMessageSeverityFlagsEXT::ERROR,
        )
        .message_type(vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION)
        .pfn_user_callback(Some(keep_message))
        .user_data((&raw const *messages).cast_mut().cast());
    let mut timing_checks = vk::ValidationFeaturesEXT::default()
        .enabled_validation_features(&[vk::ValidationFeatureEnableEXT::SYNCHRONIZATION_VALIDATION]);

    unsafe {
        let entry = ash::Entry::load_from(VULKAN_LIBRARY).map_err(|error| {
            format!("Vulkan isn't installed. Run ./setup.sh to fix this. ({error})")
        })?;
        let instance = entry
            .create_instance(
                &vk::InstanceCreateInfo::default()
                    .application_info(&app)
                    .enabled_layer_names(layers)
                    .enabled_extension_names(extensions)
                    .push_next(&mut listener)
                    .push_next(&mut timing_checks),
                None,
            )
            .map_err(|error| match error {
                vk::Result::ERROR_LAYER_NOT_PRESENT => {
                    "The Vulkan validation layer is missing. Run ./setup.sh to fix this.".into()
                }
                vk::Result::ERROR_INCOMPATIBLE_DRIVER => NO_DRIVER.into(),
                error => format!("Vulkan didn't start: {error}"),
            })?;
        let debug = ext::debug_utils::Instance::new(&entry, &instance);
        let messenger = debug.create_debug_utils_messenger(&listener, None)?;
        let result = with_device(&instance, work);
        debug.destroy_debug_utils_messenger(messenger, None);
        instance.destroy_instance(None);
        result
    }
}

fn with_device<T>(instance: &ash::Instance, work: impl FnOnce(&Gpu) -> Result<T>) -> Result<T> {
    unsafe {
        let (physical, queue_family, driver) = instance
            .enumerate_physical_devices()
            .unwrap_or_default()
            .into_iter()
            .find_map(|physical| usable_driver(instance, physical))
            .ok_or(NO_DRIVER)?;
        let device = instance.create_device(
            physical,
            &vk::DeviceCreateInfo::default()
                .queue_create_infos(&[vk::DeviceQueueCreateInfo::default()
                    .queue_family_index(queue_family)
                    .queue_priorities(&[1.0])])
                .push_next(
                    &mut vk::PhysicalDeviceVulkan13Features::default().synchronization2(true),
                ),
            None,
        )?;
        let result = work(&Gpu {
            instance,
            physical,
            device: &device,
            queue_family,
            driver,
        });
        device.destroy_device(None);
        result
    }
}

fn usable_driver(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
) -> Option<(vk::PhysicalDevice, u32, String)> {
    unsafe {
        if instance
            .get_physical_device_properties(physical)
            .api_version
            < vk::API_VERSION_1_3
        {
            return None;
        }
        let mut driver = vk::PhysicalDeviceDriverProperties::default();
        instance.get_physical_device_properties2(
            physical,
            &mut vk::PhysicalDeviceProperties2::default().push_next(&mut driver),
        );
        let name = driver
            .driver_name_as_c_str()
            .ok()?
            .to_string_lossy()
            .into_owned();
        if cfg!(target_os = "macos") && name != "KosmicKrisp" {
            return None;
        }
        let queue_family = instance
            .get_physical_device_queue_family_properties(physical)
            .iter()
            .position(|family| family.queue_flags.contains(vk::QueueFlags::GRAPHICS))?;
        Some((physical, queue_family as u32, name))
    }
}

unsafe extern "system" fn keep_message(
    _severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _kind: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT,
    messages: *mut c_void,
) -> vk::Bool32 {
    unsafe {
        let message = (*data).message_as_c_str().unwrap_or_default();
        (*messages.cast::<Mutex<Vec<String>>>())
            .lock()
            .unwrap()
            .push(message.to_string_lossy().into_owned());
    }
    vk::FALSE
}

impl Gpu<'_> {
    pub fn max_image_side(&self) -> u32 {
        unsafe { self.instance.get_physical_device_properties(self.physical) }
            .limits
            .max_image_dimension2_d
    }

    pub fn allocate(
        &self,
        requirements: vk::MemoryRequirements,
        properties: vk::MemoryPropertyFlags,
    ) -> Result<vk::DeviceMemory> {
        unsafe {
            let types = self
                .instance
                .get_physical_device_memory_properties(self.physical);
            let index = types
                .memory_types_as_slice()
                .iter()
                .enumerate()
                .position(|(index, memory)| {
                    requirements.memory_type_bits & (1 << index) != 0
                        && memory.property_flags.contains(properties)
                })
                .ok_or("The graphics driver has no suitable memory.")?;
            Ok(self.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(index as u32),
                None,
            )?)
        }
    }

    pub fn run_commands(&self, record: impl FnOnce(vk::CommandBuffer)) -> Result<()> {
        unsafe {
            let pool = self.device.create_command_pool(
                &vk::CommandPoolCreateInfo::default().queue_family_index(self.queue_family),
                None,
            )?;
            let commands = self.device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .command_buffer_count(1),
            )?[0];
            self.device.begin_command_buffer(
                commands,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            record(commands);
            self.device.end_command_buffer(commands)?;

            let queue = self.device.get_device_queue(self.queue_family, 0);
            self.device.queue_submit2(
                queue,
                &[vk::SubmitInfo2::default().command_buffer_infos(&[
                    vk::CommandBufferSubmitInfo::default().command_buffer(commands),
                ])],
                vk::Fence::null(),
            )?;
            self.device.queue_wait_idle(queue)?;
            self.device.destroy_command_pool(pool, None);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WHOLE_IMAGE;

    #[test]
    fn a_vulkan_mistake_is_an_error() {
        let result = with_gpu(|gpu| {
            let _never_destroyed = unsafe {
                gpu.device
                    .create_fence(&vk::FenceCreateInfo::default(), None)?
            };
            Ok(())
        });
        let error = result.unwrap_err().to_string();
        assert!(error.contains("VUID-vkDestroyDevice-device"), "{error}");
    }

    #[test]
    fn using_an_image_without_waiting_is_an_error() {
        let result = with_gpu(|gpu| unsafe {
            let image = gpu.device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(vk::Format::R8G8B8A8_SRGB)
                    .extent(vk::Extent3D {
                        width: 1,
                        height: 1,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .usage(vk::ImageUsageFlags::TRANSFER_DST),
                None,
            )?;
            let memory = gpu.allocate(
                gpu.device.get_image_memory_requirements(image),
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?;
            gpu.device.bind_image_memory(image, memory, 0)?;

            gpu.run_commands(|commands| {
                let ready_to_fill = [vk::ImageMemoryBarrier2::default()
                    .image(image)
                    .subresource_range(WHOLE_IMAGE)
                    .dst_stage_mask(vk::PipelineStageFlags2::CLEAR)
                    .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)];
                gpu.device.cmd_pipeline_barrier2(
                    commands,
                    &vk::DependencyInfo::default().image_memory_barriers(&ready_to_fill),
                );
                for _ in 0..2 {
                    gpu.device.cmd_clear_color_image(
                        commands,
                        image,
                        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                        &vk::ClearColorValue::default(),
                        &[WHOLE_IMAGE],
                    );
                }
            })?;

            gpu.device.destroy_image(image, None);
            gpu.device.free_memory(memory, None);
            Ok(())
        });
        let error = result.unwrap_err().to_string();
        assert!(error.contains("WRITE_AFTER_WRITE"), "{error}");
    }
}
