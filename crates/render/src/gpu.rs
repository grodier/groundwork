use std::{
    ffi::{CString, c_void},
    mem, ptr,
    rc::Rc,
    slice,
    sync::Mutex,
};

use ash::{ext, khr, vk, vk::Handle};

use crate::{Result, WHOLE_IMAGE};

pub const VULKAN_LIBRARY: &str = if cfg!(target_os = "macos") {
    "/usr/local/lib/libvulkan.dylib"
} else {
    "libvulkan.so.1"
};
pub const PICTURE_FORMAT: vk::Format = vk::Format::R8G8B8A8_SRGB;
const NO_DRIVER: &str = if cfg!(target_os = "macos") {
    "The KosmicKrisp graphics driver is missing. It needs an Apple chip and macOS 26 or later. \
     Run ./setup.sh to fix this."
} else {
    "No graphics driver here supports Vulkan 1.3. Run ./setup.sh to fix this."
};

/// Call this when SDL can't load Vulkan. With no graphics driver, SDL's error blames a missing
/// extension and never mentions the driver.
pub fn check_vulkan() -> Result<()> {
    Vulkan::new(&ValidationMessages::default(), &[]).map(drop)
}

#[derive(Clone, Default)]
pub struct ValidationMessages(Rc<Mutex<Vec<String>>>);

impl ValidationMessages {
    pub fn check<T>(&self, result: Result<T>) -> Result<T> {
        if self.0.lock().unwrap().is_empty() {
            return result;
        }
        let error = result.err();
        let mut messages = mem::take(&mut *self.0.lock().unwrap());
        if let Some(error) = error {
            messages.insert(0, error.to_string());
        }
        Err(messages.join("\n").into())
    }
}

pub struct Vulkan {
    entry: ash::Entry,
    pub instance: ash::Instance,
    debug: ext::debug_utils::Instance,
    messenger: vk::DebugUtilsMessengerEXT,
    _messages: ValidationMessages,
}

impl Vulkan {
    pub fn new(messages: &ValidationMessages, window_extensions: &[CString]) -> Result<Rc<Self>> {
        let mut layers = vec![];
        let mut extensions = vec![ext::debug_utils::NAME.as_ptr()];
        extensions.extend(window_extensions.iter().map(|name| name.as_ptr()));
        if cfg!(debug_assertions) {
            layers.push(c"VK_LAYER_KHRONOS_validation".as_ptr());
            extensions.push(ext::validation_features::NAME.as_ptr());
        }
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let mut listener = vk::DebugUtilsMessengerCreateInfoEXT::default()
            .message_severity(
                vk::DebugUtilsMessageSeverityFlagsEXT::WARNING
                    | vk::DebugUtilsMessageSeverityFlagsEXT::ERROR,
            )
            .message_type(vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION)
            .pfn_user_callback(Some(keep_message))
            .user_data(Rc::as_ptr(&messages.0).cast_mut().cast());
        let mut sync_checks = vk::ValidationFeaturesEXT::default().enabled_validation_features(&[
            vk::ValidationFeatureEnableEXT::SYNCHRONIZATION_VALIDATION,
        ]);

        unsafe {
            let entry = ash::Entry::load_from(VULKAN_LIBRARY).map_err(|error| {
                format!("Vulkan isn't installed. Run ./setup.sh to fix this. ({error})")
            })?;
            let instance = entry
                .create_instance(
                    &vk::InstanceCreateInfo::default()
                        .application_info(&app)
                        .enabled_layer_names(&layers)
                        .enabled_extension_names(&extensions)
                        .push_next(&mut listener)
                        .push_next(&mut sync_checks),
                    None,
                )
                .map_err(|error| match error {
                    vk::Result::ERROR_LAYER_NOT_PRESENT => {
                        "The Vulkan validation layer is missing. Run ./setup.sh to fix this.".into()
                    }
                    vk::Result::ERROR_INCOMPATIBLE_DRIVER => NO_DRIVER.into(),
                    error => format!("Vulkan didn't start: {error}"),
                })?;
            let mut this = Self {
                debug: ext::debug_utils::Instance::new(&entry, &instance),
                entry,
                instance,
                messenger: vk::DebugUtilsMessengerEXT::null(),
                _messages: messages.clone(),
            };
            this.messenger = this.debug.create_debug_utils_messenger(&listener, None)?;
            Ok(Rc::new(this))
        }
    }
}

impl Drop for Vulkan {
    fn drop(&mut self) {
        unsafe {
            self.debug
                .destroy_debug_utils_messenger(self.messenger, None);
            self.instance.destroy_instance(None);
        }
    }
}

pub struct Surface {
    _vulkan: Rc<Vulkan>,
    pub loader: khr::surface::Instance,
    pub handle: vk::SurfaceKHR,
}

impl Surface {
    pub fn new(vulkan: Rc<Vulkan>, create: impl FnOnce(u64) -> Result<u64>) -> Result<Self> {
        Ok(Self {
            loader: khr::surface::Instance::new(&vulkan.entry, &vulkan.instance),
            handle: vk::SurfaceKHR::from_raw(create(vulkan.instance.handle().as_raw())?),
            _vulkan: vulkan,
        })
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe { self.loader.destroy_surface(self.handle, None) };
    }
}

pub struct Gpu {
    vulkan: Rc<Vulkan>,
    pub physical: vk::PhysicalDevice,
    queue_family: u32,
    pub device: ash::Device,
    pub queue: vk::Queue,
    command_pool: vk::CommandPool,
    pub driver: String,
}

impl Gpu {
    pub fn new(vulkan: Rc<Vulkan>, surface: Option<&Surface>) -> Result<Rc<Self>> {
        let mut extensions = vec![];
        if surface.is_some() {
            extensions.push(khr::swapchain::NAME.as_ptr());
        }
        unsafe {
            let (physical, queue_family, driver) = vulkan
                .instance
                .enumerate_physical_devices()
                .unwrap_or_default()
                .into_iter()
                .find_map(|physical| usable_driver(&vulkan.instance, physical, surface))
                .ok_or(NO_DRIVER)?;
            let device = vulkan.instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&[vk::DeviceQueueCreateInfo::default()
                        .queue_family_index(queue_family)
                        .queue_priorities(&[1.0])])
                    .enabled_extension_names(&extensions)
                    .push_next(
                        &mut vk::PhysicalDeviceVulkan13Features::default()
                            .dynamic_rendering(true)
                            .synchronization2(true),
                    ),
                None,
            )?;
            let mut gpu = Self {
                vulkan,
                physical,
                queue_family,
                queue: device.get_device_queue(queue_family, 0),
                device,
                command_pool: vk::CommandPool::null(),
                driver,
            };
            gpu.command_pool = gpu.device.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .queue_family_index(queue_family)
                    .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                None,
            )?;
            Ok(Rc::new(gpu))
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_command_pool(self.command_pool, None);
            self.device.destroy_device(None);
        }
    }
}

fn usable_driver(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    surface: Option<&Surface>,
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
        let (queue_family, _) = (0..)
            .zip(instance.get_physical_device_queue_family_properties(physical))
            .find(|&(index, family)| {
                let can_show = surface.is_none_or(|surface| {
                    surface
                        .loader
                        .get_physical_device_surface_support(physical, index, surface.handle)
                        .unwrap_or(false)
                });
                can_show && family.queue_flags.contains(vk::QueueFlags::GRAPHICS)
            })?;
        Some((physical, queue_family, name))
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

impl Gpu {
    pub fn limits(&self) -> vk::PhysicalDeviceLimits {
        unsafe {
            self.vulkan
                .instance
                .get_physical_device_properties(self.physical)
        }
        .limits
    }

    /// 0 if the graphics chip can't record when it did something.
    pub fn timestamp_valid_bits(&self) -> u32 {
        let families = unsafe {
            self.vulkan
                .instance
                .get_physical_device_queue_family_properties(self.physical)
        };
        families[self.queue_family as usize].timestamp_valid_bits
    }

    pub fn create_picture_image(self: &Rc<Self>, extent: vk::Extent2D) -> Result<Image> {
        let vk::Extent2D { width, height } = extent;
        let sides = 1..=self.limits().max_image_dimension2_d;
        if !sides.contains(&width) || !sides.contains(&height) {
            return Err(format!(
                "A picture can't be {width}x{height}. {} draws 1 to {} pixels each way.",
                self.driver,
                sides.end()
            )
            .into());
        }
        self.create_image(
            extent,
            PICTURE_FORMAT,
            vk::ImageAspectFlags::COLOR,
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
        )
    }

    pub fn create_image(
        self: &Rc<Self>,
        extent: vk::Extent2D,
        format: vk::Format,
        aspect: vk::ImageAspectFlags,
        usage: vk::ImageUsageFlags,
    ) -> Result<Image> {
        unsafe {
            let mut image = Image {
                gpu: self.clone(),
                handle: self.device.create_image(
                    &vk::ImageCreateInfo::default()
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(format)
                        .extent(extent.into())
                        .mip_levels(1)
                        .array_layers(1)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .usage(usage),
                    None,
                )?,
                memory: vk::DeviceMemory::null(),
                view: vk::ImageView::null(),
            };
            image.memory = self.allocate(
                self.device.get_image_memory_requirements(image.handle),
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?;
            self.device
                .bind_image_memory(image.handle, image.memory, 0)?;
            image.view = self.create_view(image.handle, format, aspect)?;
            Ok(image)
        }
    }

    pub fn create_view(
        &self,
        image: vk::Image,
        format: vk::Format,
        aspect: vk::ImageAspectFlags,
    ) -> Result<vk::ImageView> {
        Ok(unsafe {
            self.device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(vk::ImageSubresourceRange {
                        aspect_mask: aspect,
                        ..WHOLE_IMAGE
                    }),
                None,
            )?
        })
    }

    pub fn create_buffer(
        self: &Rc<Self>,
        byte_count: usize,
        usage: vk::BufferUsageFlags,
    ) -> Result<Buffer> {
        unsafe {
            let mut buffer = Buffer {
                gpu: self.clone(),
                handle: self.device.create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(byte_count as u64)
                        .usage(usage),
                    None,
                )?,
                memory: vk::DeviceMemory::null(),
                mapped: ptr::null_mut(),
                byte_count,
            };
            buffer.memory = self.allocate(
                self.device.get_buffer_memory_requirements(buffer.handle),
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            self.device
                .bind_buffer_memory(buffer.handle, buffer.memory, 0)?;
            buffer.mapped = self.device.map_memory(
                buffer.memory,
                0,
                vk::WHOLE_SIZE,
                vk::MemoryMapFlags::empty(),
            )?;
            Ok(buffer)
        }
    }

    pub fn create_filled_buffer<T>(
        self: &Rc<Self>,
        items: &[T],
        usage: vk::BufferUsageFlags,
    ) -> Result<Buffer> {
        const SMALLEST_VULKAN_BUFFER_BYTES: usize = 1;
        let byte_count = size_of_val(items).max(SMALLEST_VULKAN_BUFFER_BYTES);
        let mut buffer = self.create_buffer(byte_count, usage)?;
        buffer.write(items);
        Ok(buffer)
    }

    fn allocate(
        &self,
        requirements: vk::MemoryRequirements,
        properties: vk::MemoryPropertyFlags,
    ) -> Result<vk::DeviceMemory> {
        unsafe {
            let types = self
                .vulkan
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

    pub fn allocate_command_buffer(&self) -> Result<vk::CommandBuffer> {
        Ok(unsafe {
            self.device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(self.command_pool)
                    .command_buffer_count(1),
            )?[0]
        })
    }

    pub fn run_commands(&self, record: impl FnOnce(vk::CommandBuffer)) -> Result<()> {
        unsafe {
            let commands = self.allocate_command_buffer()?;
            self.device.begin_command_buffer(
                commands,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            record(commands);
            self.device.end_command_buffer(commands)?;
            self.device.queue_submit2(
                self.queue,
                &[vk::SubmitInfo2::default().command_buffer_infos(&[
                    vk::CommandBufferSubmitInfo::default().command_buffer(commands),
                ])],
                vk::Fence::null(),
            )?;
            self.device.queue_wait_idle(self.queue)?;
            self.device
                .free_command_buffers(self.command_pool, &[commands]);
            Ok(())
        }
    }
}

pub struct Image {
    gpu: Rc<Gpu>,
    pub handle: vk::Image,
    memory: vk::DeviceMemory,
    pub view: vk::ImageView,
}

impl Drop for Image {
    fn drop(&mut self) {
        unsafe {
            self.gpu.device.destroy_image_view(self.view, None);
            self.gpu.device.destroy_image(self.handle, None);
            self.gpu.device.free_memory(self.memory, None);
        }
    }
}

pub struct Buffer {
    gpu: Rc<Gpu>,
    pub handle: vk::Buffer,
    memory: vk::DeviceMemory,
    mapped: *mut c_void,
    pub byte_count: usize,
}

impl Buffer {
    /// The graphics chip must have finished with the buffer.
    pub fn write<T>(&mut self, items: &[T]) {
        assert!(size_of_val(items) <= self.byte_count);
        unsafe { ptr::copy_nonoverlapping(items.as_ptr(), self.mapped.cast(), items.len()) };
    }

    /// The graphics chip must have finished with the buffer.
    pub fn read(&self) -> Vec<u8> {
        unsafe { slice::from_raw_parts(self.mapped.cast(), self.byte_count) }.to_vec()
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe {
            self.gpu.device.destroy_buffer(self.handle, None);
            self.gpu.device.free_memory(self.memory, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error_after(work: impl FnOnce(&Rc<Gpu>) -> Result<()>) -> String {
        let messages = ValidationMessages::default();
        let result = Vulkan::new(&messages, &[])
            .and_then(|vulkan| Gpu::new(vulkan, None))
            .and_then(|gpu| work(&gpu));
        messages.check(result).unwrap_err().to_string()
    }

    fn create_pixel(gpu: &Rc<Gpu>) -> Result<Image> {
        gpu.create_image(
            vk::Extent2D::default().width(1).height(1),
            vk::Format::R8G8B8A8_SRGB,
            vk::ImageAspectFlags::COLOR,
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_DST,
        )
    }

    #[test]
    fn a_vulkan_mistake_is_an_error() {
        let error = error_after(|gpu| {
            let _never_destroyed = unsafe {
                gpu.device
                    .create_fence(&vk::FenceCreateInfo::default(), None)?
            };
            Ok(())
        });
        assert!(error.contains("VUID-vkDestroyDevice-device"), "{error}");
    }

    #[test]
    fn drawing_that_fails_partway_leaves_nothing_behind() {
        let error = error_after(|gpu| {
            let _image = create_pixel(gpu)?;
            let _buffer = gpu.create_buffer(4, vk::BufferUsageFlags::TRANSFER_DST)?;
            Err("stopped partway".into())
        });
        assert_eq!(error, "stopped partway");
    }

    #[test]
    fn using_an_image_without_waiting_is_an_error() {
        let error = error_after(|gpu| {
            let image = create_pixel(gpu)?;
            gpu.run_commands(|commands| unsafe {
                let ready_to_fill = [vk::ImageMemoryBarrier2::default()
                    .image(image.handle)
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
                        image.handle,
                        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                        &vk::ClearColorValue::default(),
                        &[WHOLE_IMAGE],
                    );
                }
            })
        });
        assert!(error.contains("WRITE_AFTER_WRITE"), "{error}");
    }
}
