// Instance, device and memory: everything the window and screenshot paths share.
use crate::Result;
use ash::{ext, khr, vk};
use std::ffi::{CStr, c_void};

const VALIDATION_LAYER: &CStr = c"VK_LAYER_KHRONOS_validation";

pub struct Gpu {
    // Keeps the Vulkan library loaded for as long as we use it.
    pub entry: ash::Entry,
    pub instance: ash::Instance,
    debug: Option<(ext::debug_utils::Instance, vk::DebugUtilsMessengerEXT)>,
    /// `None` when rendering without a window.
    pub surface: Option<vk::SurfaceKHR>,
    pub physical: vk::PhysicalDevice,
    pub device: ash::Device,
    pub queue_family: u32,
    pub queue: vk::Queue,
}

/// An image with its own memory and a view of the whole of it.
pub struct Image {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub memory: vk::DeviceMemory,
}

pub struct Buffer {
    pub buffer: vk::Buffer,
    pub memory: vk::DeviceMemory,
}

impl Gpu {
    /// Pass a window to be able to present to it, or `None` to render off screen.
    pub fn new(window: Option<&sdl3::video::Window>) -> Result<Gpu> {
        // Vulkan calls are `unsafe` in ash: the compiler cannot check the C API's rules.
        unsafe {
            let entry = ash::Entry::load()?;

            let layers = entry.enumerate_instance_layer_properties()?;
            let validate = cfg!(debug_assertions)
                && layers
                    .iter()
                    .any(|l| l.layer_name_as_c_str() == Ok(VALIDATION_LAYER));
            if cfg!(debug_assertions) && !validate {
                eprintln!("validation layer not found, running without it");
            }

            // SDL says which extensions its kind of window needs.
            let mut extensions: Vec<std::ffi::CString> = Vec::new();
            if let Some(window) = window {
                for name in window.vulkan_instance_extensions()? {
                    extensions.push(std::ffi::CString::new(name)?);
                }
            }
            if validate {
                extensions.push(ext::debug_utils::NAME.into());
            }
            // MoltenVK (macOS) is hidden unless we ask for "portability" drivers.
            let available = entry.enumerate_instance_extension_properties(None)?;
            let mut flags = vk::InstanceCreateFlags::empty();
            if has_extension(&available, khr::portability_enumeration::NAME) {
                extensions.push(khr::portability_enumeration::NAME.into());
                flags |= vk::InstanceCreateFlags::ENUMERATE_PORTABILITY_KHR;
            }

            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let extension_ptrs: Vec<_> = extensions.iter().map(|e| e.as_ptr()).collect();
            let layer_ptrs = if validate {
                vec![VALIDATION_LAYER.as_ptr()]
            } else {
                vec![]
            };
            let instance = entry.create_instance(
                &vk::InstanceCreateInfo::default()
                    .flags(flags)
                    .application_info(&app)
                    .enabled_extension_names(&extension_ptrs)
                    .enabled_layer_names(&layer_ptrs),
                None,
            )?;

            let debug = if validate {
                let loader = ext::debug_utils::Instance::new(&entry, &instance);
                let info = vk::DebugUtilsMessengerCreateInfoEXT::default()
                    .message_severity(
                        vk::DebugUtilsMessageSeverityFlagsEXT::WARNING
                            | vk::DebugUtilsMessageSeverityFlagsEXT::ERROR,
                    )
                    .message_type(
                        vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                            | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                            | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
                    )
                    .pfn_user_callback(Some(print_message));
                let messenger = loader.create_debug_utils_messenger(&info, None)?;
                Some((loader, messenger))
            } else {
                None
            };

            let surface = match window {
                Some(window) => Some(window.vulkan_create_surface(instance.handle())?),
                None => None,
            };

            let (physical, queue_family) = pick_device(&entry, &instance, surface)?;

            let mut device_extensions = Vec::new();
            if surface.is_some() {
                device_extensions.push(khr::swapchain::NAME.as_ptr());
            }
            // The spec requires enabling this whenever the device offers it (MoltenVK does).
            let available = instance.enumerate_device_extension_properties(physical)?;
            if has_extension(&available, khr::portability_subset::NAME) {
                device_extensions.push(khr::portability_subset::NAME.as_ptr());
            }

            let priorities = [1.0];
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(queue_family)
                .queue_priorities(&priorities)];
            let mut features13 = vk::PhysicalDeviceVulkan13Features::default()
                .dynamic_rendering(true)
                .synchronization2(true);
            let device = instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .enabled_extension_names(&device_extensions)
                    .push_next(&mut features13),
                None,
            )?;
            let queue = device.get_device_queue(queue_family, 0);

            Ok(Gpu {
                entry,
                instance,
                debug,
                surface,
                physical,
                device,
                queue_family,
                queue,
            })
        }
    }

    fn allocate(
        &self,
        needs: vk::MemoryRequirements,
        wanted: vk::MemoryPropertyFlags,
    ) -> Result<vk::DeviceMemory> {
        unsafe {
            let memory = self
                .instance
                .get_physical_device_memory_properties(self.physical);
            let index = (0..memory.memory_type_count)
                .find(|&i| {
                    needs.memory_type_bits & (1 << i) != 0
                        && memory.memory_types[i as usize]
                            .property_flags
                            .contains(wanted)
                })
                .ok_or("no suitable memory type")?;
            let info = vk::MemoryAllocateInfo::default()
                .allocation_size(needs.size)
                .memory_type_index(index);
            Ok(self.device.allocate_memory(&info, None)?)
        }
    }

    /// A buffer the CPU can write and read directly.
    pub fn create_buffer(&self, size: u64, usage: vk::BufferUsageFlags) -> Result<Buffer> {
        unsafe {
            let info = vk::BufferCreateInfo::default().size(size).usage(usage);
            let buffer = self.device.create_buffer(&info, None)?;
            let memory = self.allocate(
                self.device.get_buffer_memory_requirements(buffer),
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            self.device.bind_buffer_memory(buffer, memory, 0)?;
            Ok(Buffer { buffer, memory })
        }
    }

    pub fn create_image(
        &self,
        extent: vk::Extent2D,
        format: vk::Format,
        usage: vk::ImageUsageFlags,
        aspect: vk::ImageAspectFlags,
    ) -> Result<Image> {
        unsafe {
            let info = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(format)
                .extent(extent.into())
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .usage(usage);
            let image = self.device.create_image(&info, None)?;
            let memory = self.allocate(
                self.device.get_image_memory_requirements(image),
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?;
            self.device.bind_image_memory(image, memory, 0)?;
            let view = self.create_view(image, format, aspect)?;
            Ok(Image {
                image,
                view,
                memory,
            })
        }
    }

    pub fn create_view(
        &self,
        image: vk::Image,
        format: vk::Format,
        aspect: vk::ImageAspectFlags,
    ) -> Result<vk::ImageView> {
        let info = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format)
            .subresource_range(whole_image(aspect));
        Ok(unsafe { self.device.create_image_view(&info, None)? })
    }

    pub fn destroy_image(&self, image: &Image) {
        unsafe {
            self.device.destroy_image_view(image.view, None);
            self.device.destroy_image(image.image, None);
            self.device.free_memory(image.memory, None);
        }
    }

    pub fn destroy_buffer(&self, buffer: &Buffer) {
        unsafe {
            self.device.destroy_buffer(buffer.buffer, None);
            self.device.free_memory(buffer.memory, None);
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_device(None);
            if let Some(surface) = self.surface {
                khr::surface::Instance::new(&self.entry, &self.instance)
                    .destroy_surface(surface, None);
            }
            if let Some((loader, messenger)) = &self.debug {
                loader.destroy_debug_utils_messenger(*messenger, None);
            }
            self.instance.destroy_instance(None);
        }
    }
}

pub fn whole_image(aspect: vk::ImageAspectFlags) -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(aspect)
        .level_count(1)
        .layer_count(1)
}

fn has_extension(available: &[vk::ExtensionProperties], name: &CStr) -> bool {
    available
        .iter()
        .any(|e| e.extension_name_as_c_str() == Ok(name))
}

/// The best Vulkan 1.3 GPU with a queue that can draw (and present, if there is a surface).
unsafe fn pick_device(
    entry: &ash::Entry,
    instance: &ash::Instance,
    surface: Option<vk::SurfaceKHR>,
) -> Result<(vk::PhysicalDevice, u32)> {
    let surfaces = khr::surface::Instance::new(entry, instance);
    let mut best = None;
    let mut best_score = 0;
    unsafe {
        for physical in instance.enumerate_physical_devices()? {
            let properties = instance.get_physical_device_properties(physical);
            if properties.api_version < vk::API_VERSION_1_3 {
                continue;
            }
            let score = match properties.device_type {
                vk::PhysicalDeviceType::DISCRETE_GPU => 3,
                vk::PhysicalDeviceType::INTEGRATED_GPU => 2,
                _ => 1,
            };
            let families = instance.get_physical_device_queue_family_properties(physical);
            for (index, family) in (0..).zip(&families) {
                let can_present = match surface {
                    Some(s) => surfaces.get_physical_device_surface_support(physical, index, s)?,
                    None => true,
                };
                let can_draw = family.queue_flags.contains(vk::QueueFlags::GRAPHICS);
                if can_draw && can_present && score > best_score {
                    best = Some((physical, index));
                    best_score = score;
                }
            }
        }
    }
    best.ok_or_else(|| "no GPU with Vulkan 1.3".into())
}

/// Vulkan calls this with validation messages.
unsafe extern "system" fn print_message(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _kind: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT,
    _user: *mut c_void,
) -> vk::Bool32 {
    let message = unsafe { (*data).message_as_c_str() };
    eprintln!(
        "vulkan {severity:?}: {}",
        message.unwrap_or_default().to_string_lossy()
    );
    vk::FALSE
}
