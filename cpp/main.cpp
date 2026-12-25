// A ground square and a spinning cube, drawn with Vulkan 1.3.
#include <SDL3/SDL.h>
#include <SDL3/SDL_main.h>
#include <SDL3/SDL_vulkan.h>
#include <vulkan/vulkan.h>

#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

#define VK_CHECK(call)                                                               \
    do {                                                                             \
        VkResult result_ = (call);                                                   \
        if (result_ != VK_SUCCESS) {                                                 \
            std::fprintf(stderr, "%s:%d: %s returned %d\n", __FILE__, __LINE__, #call, \
                         static_cast<int>(result_));                                 \
            std::exit(1);                                                            \
        }                                                                            \
    } while (0)

static void fail(const char* what) {
    std::fprintf(stderr, "%s: %s\n", what, SDL_GetError());
    std::exit(1);
}

// ---------------------------------------------------------------- Math

// Column-major, as the shader expects: element (row r, column c) is m[c * 4 + r].
using Mat4 = std::array<float, 16>;

struct Vec3 {
    float x, y, z;
};

static Vec3 operator-(Vec3 a, Vec3 b) { return {a.x - b.x, a.y - b.y, a.z - b.z}; }
static float dot(Vec3 a, Vec3 b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
static Vec3 cross(Vec3 a, Vec3 b) {
    return {a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x};
}
static Vec3 normalize(Vec3 v) {
    float length = std::sqrt(dot(v, v));
    return {v.x / length, v.y / length, v.z / length};
}

static Mat4 operator*(const Mat4& a, const Mat4& b) {
    Mat4 out{};
    for (int c = 0; c < 4; c++)
        for (int r = 0; r < 4; r++)
            for (int k = 0; k < 4; k++) out[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k];
    return out;
}

static Mat4 rotateY(float angle) {
    float c = std::cos(angle), s = std::sin(angle);
    return {c, 0, -s, 0,  0, 1, 0, 0,  s, 0, c, 0,  0, 0, 0, 1};
}

static Mat4 translate(Vec3 v) {
    return {1, 0, 0, 0,  0, 1, 0, 0,  0, 0, 1, 0,  v.x, v.y, v.z, 1};
}

static Mat4 scale(float s) {
    return {s, 0, 0, 0,  0, s, 0, 0,  0, 0, s, 0,  0, 0, 0, 1};
}

static Mat4 lookAt(Vec3 eye, Vec3 target) {
    Vec3 f = normalize(target - eye);
    Vec3 s = normalize(cross(f, {0, 1, 0}));
    Vec3 u = cross(s, f);
    return {s.x, u.x, -f.x, 0,  s.y, u.y, -f.y, 0,  s.z, u.z, -f.z, 0,
            -dot(s, eye), -dot(u, eye), dot(f, eye), 1};
}

// Vulkan clip space: y points down and depth runs from 0 to 1.
static Mat4 perspective(float fovY, float aspect, float nearZ, float farZ) {
    float t = 1.0f / std::tan(fovY / 2);
    return {t / aspect, 0, 0, 0,  0, -t, 0, 0,
            0, 0, farZ / (nearZ - farZ), -1,  0, 0, nearZ * farZ / (nearZ - farZ), 0};
}

// ---------------------------------------------------------------- Scene

struct Vertex {
    Vec3 position;
    Vec3 normal;  // the direction the face points
};

struct Face {
    Vec3 normal;
    Vec3 corners[4];  // in order around the face
};

// The ground, then the six faces of a cube 1 unit wide standing on y = 0.
static const Face faces[] = {
    {{0, 1, 0}, {{-2.5f, 0, -2.5f}, {-2.5f, 0, 2.5f}, {2.5f, 0, 2.5f}, {2.5f, 0, -2.5f}}},
    {{1, 0, 0}, {{.5f, 0, -.5f}, {.5f, 1, -.5f}, {.5f, 1, .5f}, {.5f, 0, .5f}}},
    {{-1, 0, 0}, {{-.5f, 0, -.5f}, {-.5f, 0, .5f}, {-.5f, 1, .5f}, {-.5f, 1, -.5f}}},
    {{0, 1, 0}, {{-.5f, 1, -.5f}, {-.5f, 1, .5f}, {.5f, 1, .5f}, {.5f, 1, -.5f}}},
    {{0, -1, 0}, {{-.5f, 0, -.5f}, {.5f, 0, -.5f}, {.5f, 0, .5f}, {-.5f, 0, .5f}}},
    {{0, 0, 1}, {{-.5f, 0, .5f}, {.5f, 0, .5f}, {.5f, 1, .5f}, {-.5f, 1, .5f}}},
    {{0, 0, -1}, {{-.5f, 0, -.5f}, {-.5f, 1, -.5f}, {.5f, 1, -.5f}, {.5f, 0, -.5f}}},
};

static const uint32_t groundVertexCount = 6;
static const uint32_t cubeVertexCount = 36;

// Two triangles per face.
static std::vector<Vertex> buildVertices() {
    std::vector<Vertex> vertices;
    for (const Face& face : faces)
        for (int corner : {0, 1, 2, 0, 2, 3})
            vertices.push_back({face.corners[corner], face.normal});
    return vertices;
}

// Must match PushData in cube.slang.
struct PushData {
    Mat4 mvp;
    float color[4];
    float toLight[4];
};

// Draws one mesh from the vertex buffer. `model` places it in the world: it may only
// move, rotate and scale evenly, or the lighting comes out wrong.
static void drawMesh(VkCommandBuffer cmd, VkPipelineLayout layout, const Mat4& viewProjection,
                     const Mat4& model, Vec3 color, uint32_t firstVertex, uint32_t vertexCount) {
    const Vec3 toLight = normalize({-0.7f, 0.7f, 0.4f});  // one light, up and to the left
    // Turn the light the opposite way to the model: dot it with the model's x, y and z axes.
    Vec3 local = normalize({dot({model[0], model[1], model[2]}, toLight),
                            dot({model[4], model[5], model[6]}, toLight),
                            dot({model[8], model[9], model[10]}, toLight)});
    PushData push{viewProjection * model,
                  {color.x, color.y, color.z, 1},
                  {local.x, local.y, local.z, 0}};
    vkCmdPushConstants(cmd, layout, VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT, 0,
                       sizeof push, &push);
    vkCmdDraw(cmd, vertexCount, 1, firstVertex, 0);
}

// ---------------------------------------------------------------- Vulkan setup

struct Gpu {
    VkInstance instance = VK_NULL_HANDLE;
    VkDebugUtilsMessengerEXT messenger = VK_NULL_HANDLE;
    VkSurfaceKHR surface = VK_NULL_HANDLE;  // null when taking a screenshot
    VkPhysicalDevice physical = VK_NULL_HANDLE;
    VkDevice device = VK_NULL_HANDLE;
    uint32_t queueFamily = 0;
    VkQueue queue = VK_NULL_HANDLE;
};

struct Image {
    VkImage image = VK_NULL_HANDLE;
    VkDeviceMemory memory = VK_NULL_HANDLE;
    VkImageView view = VK_NULL_HANDLE;
};

struct Buffer {
    VkBuffer buffer = VK_NULL_HANDLE;
    VkDeviceMemory memory = VK_NULL_HANDLE;
};

struct Pipeline {
    VkPipelineLayout layout = VK_NULL_HANDLE;
    VkPipeline pipeline = VK_NULL_HANDLE;
};

static const VkFormat depthFormat = VK_FORMAT_D32_SFLOAT;

static VKAPI_ATTR VkBool32 VKAPI_CALL onValidation(VkDebugUtilsMessageSeverityFlagBitsEXT,
                                                   VkDebugUtilsMessageTypeFlagsEXT,
                                                   const VkDebugUtilsMessengerCallbackDataEXT* data,
                                                   void*) {
    std::fprintf(stderr, "[validation] %s\n", data->pMessage);
    return VK_FALSE;
}

static bool hasExtension(const std::vector<VkExtensionProperties>& list, const char* name) {
    return std::any_of(list.begin(), list.end(), [&](const VkExtensionProperties& e) {
        return std::strcmp(e.extensionName, name) == 0;
    });
}

static void createInstance(Gpu& gpu, bool windowed) {
    std::vector<const char*> layers;
    std::vector<const char*> extensions;

    if (windowed) {
        uint32_t count = 0;
        const char* const* names = SDL_Vulkan_GetInstanceExtensions(&count);
        if (!names) fail("SDL_Vulkan_GetInstanceExtensions");
        extensions.assign(names, names + count);
    }

    uint32_t count = 0;
    VK_CHECK(vkEnumerateInstanceExtensionProperties(nullptr, &count, nullptr));
    std::vector<VkExtensionProperties> available(count);
    VK_CHECK(vkEnumerateInstanceExtensionProperties(nullptr, &count, available.data()));

    // macOS: MoltenVK is a "portability" driver and is hidden unless we ask for it.
    VkInstanceCreateFlags flags = 0;
    if (hasExtension(available, VK_KHR_PORTABILITY_ENUMERATION_EXTENSION_NAME)) {
        extensions.push_back(VK_KHR_PORTABILITY_ENUMERATION_EXTENSION_NAME);
        flags |= VK_INSTANCE_CREATE_ENUMERATE_PORTABILITY_BIT_KHR;
    }

    bool validate = false;
#ifndef NDEBUG
    VK_CHECK(vkEnumerateInstanceLayerProperties(&count, nullptr));
    std::vector<VkLayerProperties> layerList(count);
    VK_CHECK(vkEnumerateInstanceLayerProperties(&count, layerList.data()));
    for (const VkLayerProperties& layer : layerList)
        if (std::strcmp(layer.layerName, "VK_LAYER_KHRONOS_validation") == 0) validate = true;
    if (validate) {
        layers.push_back("VK_LAYER_KHRONOS_validation");
        extensions.push_back(VK_EXT_DEBUG_UTILS_EXTENSION_NAME);
    }
    std::fprintf(stderr, "validation: %s\n", validate ? "on" : "layer not found");
#endif

    VkDebugUtilsMessengerCreateInfoEXT debug{
        .sType = VK_STRUCTURE_TYPE_DEBUG_UTILS_MESSENGER_CREATE_INFO_EXT,
        .messageSeverity = VK_DEBUG_UTILS_MESSAGE_SEVERITY_WARNING_BIT_EXT |
                           VK_DEBUG_UTILS_MESSAGE_SEVERITY_ERROR_BIT_EXT,
        .messageType = VK_DEBUG_UTILS_MESSAGE_TYPE_GENERAL_BIT_EXT |
                       VK_DEBUG_UTILS_MESSAGE_TYPE_VALIDATION_BIT_EXT,
        .pfnUserCallback = onValidation,
    };
    VkApplicationInfo app{
        .sType = VK_STRUCTURE_TYPE_APPLICATION_INFO,
        .apiVersion = VK_API_VERSION_1_3,
    };
    VkInstanceCreateInfo info{
        .sType = VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO,
        .pNext = validate ? &debug : nullptr,  // also covers instance create and destroy
        .flags = flags,
        .pApplicationInfo = &app,
        .enabledLayerCount = static_cast<uint32_t>(layers.size()),
        .ppEnabledLayerNames = layers.data(),
        .enabledExtensionCount = static_cast<uint32_t>(extensions.size()),
        .ppEnabledExtensionNames = extensions.data(),
    };
    VK_CHECK(vkCreateInstance(&info, nullptr, &gpu.instance));

    if (validate) {
        auto create = reinterpret_cast<PFN_vkCreateDebugUtilsMessengerEXT>(
            vkGetInstanceProcAddr(gpu.instance, "vkCreateDebugUtilsMessengerEXT"));
        VK_CHECK(create(gpu.instance, &debug, nullptr, &gpu.messenger));
    }
}

static void createDevice(Gpu& gpu) {
    uint32_t count = 0;
    VK_CHECK(vkEnumeratePhysicalDevices(gpu.instance, &count, nullptr));
    std::vector<VkPhysicalDevice> devices(count);
    VK_CHECK(vkEnumeratePhysicalDevices(gpu.instance, &count, devices.data()));

    for (VkPhysicalDevice candidate : devices) {
        VkPhysicalDeviceProperties properties;
        vkGetPhysicalDeviceProperties(candidate, &properties);
        if (properties.apiVersion < VK_API_VERSION_1_3) continue;

        uint32_t familyCount = 0;
        vkGetPhysicalDeviceQueueFamilyProperties(candidate, &familyCount, nullptr);
        std::vector<VkQueueFamilyProperties> families(familyCount);
        vkGetPhysicalDeviceQueueFamilyProperties(candidate, &familyCount, families.data());

        for (uint32_t i = 0; i < familyCount; i++) {
            if (!(families[i].queueFlags & VK_QUEUE_GRAPHICS_BIT)) continue;
            if (gpu.surface) {
                VkBool32 canPresent = VK_FALSE;
                VK_CHECK(vkGetPhysicalDeviceSurfaceSupportKHR(candidate, i, gpu.surface, &canPresent));
                if (!canPresent) continue;
            }
            gpu.physical = candidate;
            gpu.queueFamily = i;
            break;
        }
        if (gpu.physical) {
            std::fprintf(stderr, "device: %s\n", properties.deviceName);
            break;
        }
    }
    if (!gpu.physical) {
        std::fprintf(stderr, "no GPU with Vulkan 1.3 found\n");
        std::exit(1);
    }

    VK_CHECK(vkEnumerateDeviceExtensionProperties(gpu.physical, nullptr, &count, nullptr));
    std::vector<VkExtensionProperties> available(count);
    VK_CHECK(vkEnumerateDeviceExtensionProperties(gpu.physical, nullptr, &count, available.data()));

    std::vector<const char*> extensions;
    if (gpu.surface) extensions.push_back(VK_KHR_SWAPCHAIN_EXTENSION_NAME);
    // The spec requires enabling this when the driver offers it (MoltenVK does).
    if (hasExtension(available, "VK_KHR_portability_subset"))
        extensions.push_back("VK_KHR_portability_subset");

    VkPhysicalDeviceVulkan13Features features{
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_FEATURES,
        .synchronization2 = VK_TRUE,
        .dynamicRendering = VK_TRUE,  // draw without render pass and framebuffer objects
    };
    float priority = 1.0f;
    VkDeviceQueueCreateInfo queueInfo{
        .sType = VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO,
        .queueFamilyIndex = gpu.queueFamily,
        .queueCount = 1,
        .pQueuePriorities = &priority,
    };
    VkDeviceCreateInfo info{
        .sType = VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO,
        .pNext = &features,
        .queueCreateInfoCount = 1,
        .pQueueCreateInfos = &queueInfo,
        .enabledExtensionCount = static_cast<uint32_t>(extensions.size()),
        .ppEnabledExtensionNames = extensions.data(),
    };
    VK_CHECK(vkCreateDevice(gpu.physical, &info, nullptr, &gpu.device));
    vkGetDeviceQueue(gpu.device, gpu.queueFamily, 0, &gpu.queue);
}

static void destroyGpu(Gpu& gpu) {
    vkDestroyDevice(gpu.device, nullptr);
    if (gpu.surface) vkDestroySurfaceKHR(gpu.instance, gpu.surface, nullptr);
    if (gpu.messenger) {
        auto destroy = reinterpret_cast<PFN_vkDestroyDebugUtilsMessengerEXT>(
            vkGetInstanceProcAddr(gpu.instance, "vkDestroyDebugUtilsMessengerEXT"));
        destroy(gpu.instance, gpu.messenger, nullptr);
    }
    vkDestroyInstance(gpu.instance, nullptr);
}

// ---------------------------------------------------------------- Resources

static VkDeviceMemory allocate(const Gpu& gpu, VkMemoryRequirements needs,
                               VkMemoryPropertyFlags wanted) {
    VkPhysicalDeviceMemoryProperties memory;
    vkGetPhysicalDeviceMemoryProperties(gpu.physical, &memory);
    for (uint32_t i = 0; i < memory.memoryTypeCount; i++) {
        if ((needs.memoryTypeBits & (1u << i)) &&
            (memory.memoryTypes[i].propertyFlags & wanted) == wanted) {
            VkMemoryAllocateInfo info{
                .sType = VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,
                .allocationSize = needs.size,
                .memoryTypeIndex = i,
            };
            VkDeviceMemory result;
            VK_CHECK(vkAllocateMemory(gpu.device, &info, nullptr, &result));
            return result;
        }
    }
    std::fprintf(stderr, "no suitable memory type\n");
    std::exit(1);
}

// A buffer the CPU can write and read directly.
static Buffer createBuffer(const Gpu& gpu, VkDeviceSize size, VkBufferUsageFlags usage) {
    Buffer buffer;
    VkBufferCreateInfo info{
        .sType = VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO,
        .size = size,
        .usage = usage,
    };
    VK_CHECK(vkCreateBuffer(gpu.device, &info, nullptr, &buffer.buffer));
    VkMemoryRequirements needs;
    vkGetBufferMemoryRequirements(gpu.device, buffer.buffer, &needs);
    buffer.memory = allocate(gpu, needs, VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT |
                                             VK_MEMORY_PROPERTY_HOST_COHERENT_BIT);
    VK_CHECK(vkBindBufferMemory(gpu.device, buffer.buffer, buffer.memory, 0));
    return buffer;
}

static void destroyBuffer(const Gpu& gpu, Buffer& buffer) {
    vkDestroyBuffer(gpu.device, buffer.buffer, nullptr);
    vkFreeMemory(gpu.device, buffer.memory, nullptr);
}

static VkImageView createView(const Gpu& gpu, VkImage image, VkFormat format,
                              VkImageAspectFlags aspect) {
    VkImageViewCreateInfo info{
        .sType = VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO,
        .image = image,
        .viewType = VK_IMAGE_VIEW_TYPE_2D,
        .format = format,
        .subresourceRange = {aspect, 0, 1, 0, 1},
    };
    VkImageView view;
    VK_CHECK(vkCreateImageView(gpu.device, &info, nullptr, &view));
    return view;
}

static Image createImage(const Gpu& gpu, VkExtent2D extent, VkFormat format,
                         VkImageUsageFlags usage, VkImageAspectFlags aspect) {
    Image image;
    VkImageCreateInfo info{
        .sType = VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO,
        .imageType = VK_IMAGE_TYPE_2D,
        .format = format,
        .extent = {extent.width, extent.height, 1},
        .mipLevels = 1,
        .arrayLayers = 1,
        .samples = VK_SAMPLE_COUNT_1_BIT,
        .tiling = VK_IMAGE_TILING_OPTIMAL,
        .usage = usage,
    };
    VK_CHECK(vkCreateImage(gpu.device, &info, nullptr, &image.image));
    VkMemoryRequirements needs;
    vkGetImageMemoryRequirements(gpu.device, image.image, &needs);
    image.memory = allocate(gpu, needs, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT);
    VK_CHECK(vkBindImageMemory(gpu.device, image.image, image.memory, 0));
    image.view = createView(gpu, image.image, format, aspect);
    return image;
}

static void destroyImage(const Gpu& gpu, Image& image) {
    vkDestroyImageView(gpu.device, image.view, nullptr);
    vkDestroyImage(gpu.device, image.image, nullptr);
    vkFreeMemory(gpu.device, image.memory, nullptr);
    image = {};
}

static VkShaderModule loadShader(const Gpu& gpu) {
    // The build puts cube.spv next to the program.
    std::string path = std::string(SDL_GetBasePath()) + "cube.spv";
    size_t size = 0;
    void* code = SDL_LoadFile(path.c_str(), &size);
    if (!code) fail(path.c_str());
    VkShaderModuleCreateInfo info{
        .sType = VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO,
        .codeSize = size,
        .pCode = static_cast<const uint32_t*>(code),
    };
    VkShaderModule module;
    VK_CHECK(vkCreateShaderModule(gpu.device, &info, nullptr, &module));
    SDL_free(code);
    return module;
}

static Pipeline createPipeline(const Gpu& gpu, VkFormat colorFormat) {
    Pipeline result;
    VkPushConstantRange range{VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT, 0,
                              sizeof(PushData)};
    VkPipelineLayoutCreateInfo layoutInfo{
        .sType = VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO,
        .pushConstantRangeCount = 1,
        .pPushConstantRanges = &range,
    };
    VK_CHECK(vkCreatePipelineLayout(gpu.device, &layoutInfo, nullptr, &result.layout));

    VkShaderModule shader = loadShader(gpu);
    VkPipelineShaderStageCreateInfo stages[2] = {
        {.sType = VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO,
         .stage = VK_SHADER_STAGE_VERTEX_BIT,
         .module = shader,
         .pName = "vertexMain"},
        {.sType = VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO,
         .stage = VK_SHADER_STAGE_FRAGMENT_BIT,
         .module = shader,
         .pName = "fragmentMain"},
    };
    VkVertexInputBindingDescription binding{0, sizeof(Vertex), VK_VERTEX_INPUT_RATE_VERTEX};
    VkVertexInputAttributeDescription attributes[] = {
        {0, 0, VK_FORMAT_R32G32B32_SFLOAT, offsetof(Vertex, position)},
        {1, 0, VK_FORMAT_R32G32B32_SFLOAT, offsetof(Vertex, normal)},
    };
    VkPipelineVertexInputStateCreateInfo vertexInput{
        .sType = VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO,
        .vertexBindingDescriptionCount = 1,
        .pVertexBindingDescriptions = &binding,
        .vertexAttributeDescriptionCount = 2,
        .pVertexAttributeDescriptions = attributes,
    };
    VkPipelineInputAssemblyStateCreateInfo assembly{
        .sType = VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO,
        .topology = VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST,
    };
    // Viewport and scissor are set while recording, so resizing needs no new pipeline.
    VkPipelineViewportStateCreateInfo viewport{
        .sType = VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO,
        .viewportCount = 1,
        .scissorCount = 1,
    };
    VkPipelineRasterizationStateCreateInfo raster{
        .sType = VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO,
        .polygonMode = VK_POLYGON_MODE_FILL,
        .cullMode = VK_CULL_MODE_NONE,
        .lineWidth = 1.0f,
    };
    VkPipelineMultisampleStateCreateInfo multisample{
        .sType = VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO,
        .rasterizationSamples = VK_SAMPLE_COUNT_1_BIT,
    };
    VkPipelineDepthStencilStateCreateInfo depth{
        .sType = VK_STRUCTURE_TYPE_PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO,
        .depthTestEnable = VK_TRUE,
        .depthWriteEnable = VK_TRUE,
        .depthCompareOp = VK_COMPARE_OP_LESS,
    };
    VkPipelineColorBlendAttachmentState attachment{
        .colorWriteMask = VK_COLOR_COMPONENT_R_BIT | VK_COLOR_COMPONENT_G_BIT |
                          VK_COLOR_COMPONENT_B_BIT | VK_COLOR_COMPONENT_A_BIT,
    };
    VkPipelineColorBlendStateCreateInfo blend{
        .sType = VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO,
        .attachmentCount = 1,
        .pAttachments = &attachment,
    };
    VkDynamicState dynamicStates[] = {VK_DYNAMIC_STATE_VIEWPORT, VK_DYNAMIC_STATE_SCISSOR};
    VkPipelineDynamicStateCreateInfo dynamic{
        .sType = VK_STRUCTURE_TYPE_PIPELINE_DYNAMIC_STATE_CREATE_INFO,
        .dynamicStateCount = 2,
        .pDynamicStates = dynamicStates,
    };
    VkPipelineRenderingCreateInfo rendering{
        .sType = VK_STRUCTURE_TYPE_PIPELINE_RENDERING_CREATE_INFO,
        .colorAttachmentCount = 1,
        .pColorAttachmentFormats = &colorFormat,
        .depthAttachmentFormat = depthFormat,
    };
    VkGraphicsPipelineCreateInfo info{
        .sType = VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO,
        .pNext = &rendering,
        .stageCount = 2,
        .pStages = stages,
        .pVertexInputState = &vertexInput,
        .pInputAssemblyState = &assembly,
        .pViewportState = &viewport,
        .pRasterizationState = &raster,
        .pMultisampleState = &multisample,
        .pDepthStencilState = &depth,
        .pColorBlendState = &blend,
        .pDynamicState = &dynamic,
        .layout = result.layout,
    };
    VK_CHECK(vkCreateGraphicsPipelines(gpu.device, VK_NULL_HANDLE, 1, &info, nullptr,
                                       &result.pipeline));
    vkDestroyShaderModule(gpu.device, shader, nullptr);
    return result;
}

// ---------------------------------------------------------------- Recording

// Moves an image to a new layout: work in the "src" stage finishes before "dst" starts.
static void transition(VkCommandBuffer cmd, VkImage image, VkImageAspectFlags aspect,
                       VkImageLayout from, VkImageLayout to,
                       VkPipelineStageFlags2 srcStage, VkAccessFlags2 srcAccess,
                       VkPipelineStageFlags2 dstStage, VkAccessFlags2 dstAccess) {
    VkImageMemoryBarrier2 barrier{
        .sType = VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER_2,
        .srcStageMask = srcStage,
        .srcAccessMask = srcAccess,
        .dstStageMask = dstStage,
        .dstAccessMask = dstAccess,
        .oldLayout = from,
        .newLayout = to,
        .srcQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED,
        .dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED,
        .image = image,
        .subresourceRange = {aspect, 0, 1, 0, 1},
    };
    VkDependencyInfo dependency{
        .sType = VK_STRUCTURE_TYPE_DEPENDENCY_INFO,
        .imageMemoryBarrierCount = 1,
        .pImageMemoryBarriers = &barrier,
    };
    vkCmdPipelineBarrier2(cmd, &dependency);
}

// Draws the whole scene at time t. The colour image is left ready to be drawn to;
// the caller transitions it onwards.
static void recordScene(VkCommandBuffer cmd, const Pipeline& pipeline, const Buffer& vertexBuffer,
                        VkImage color, VkImageView colorView, const Image& depth,
                        VkExtent2D extent, float t) {
    transition(cmd, color, VK_IMAGE_ASPECT_COLOR_BIT,
               VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
               VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT, 0,
               VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
               VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT);
    // All frames share one depth image, so wait for the previous frame's depth writes.
    VkPipelineStageFlags2 depthStages = VK_PIPELINE_STAGE_2_EARLY_FRAGMENT_TESTS_BIT |
                                        VK_PIPELINE_STAGE_2_LATE_FRAGMENT_TESTS_BIT;
    transition(cmd, depth.image, VK_IMAGE_ASPECT_DEPTH_BIT,
               VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_DEPTH_ATTACHMENT_OPTIMAL,
               depthStages, VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT,
               depthStages,
               VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_READ_BIT |
                   VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT);

    VkRenderingAttachmentInfo colorAttachment{
        .sType = VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO,
        .imageView = colorView,
        .imageLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        .loadOp = VK_ATTACHMENT_LOAD_OP_CLEAR,
        .storeOp = VK_ATTACHMENT_STORE_OP_STORE,
        .clearValue = {.color = {{0.25f, 0.45f, 0.75f, 1.0f}}},
    };
    VkRenderingAttachmentInfo depthAttachment{
        .sType = VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO,
        .imageView = depth.view,
        .imageLayout = VK_IMAGE_LAYOUT_DEPTH_ATTACHMENT_OPTIMAL,
        .loadOp = VK_ATTACHMENT_LOAD_OP_CLEAR,
        .storeOp = VK_ATTACHMENT_STORE_OP_DONT_CARE,
        .clearValue = {.depthStencil = {1.0f, 0}},
    };
    VkRenderingInfo rendering{
        .sType = VK_STRUCTURE_TYPE_RENDERING_INFO,
        .renderArea = {{0, 0}, extent},
        .layerCount = 1,
        .colorAttachmentCount = 1,
        .pColorAttachments = &colorAttachment,
        .pDepthAttachment = &depthAttachment,
    };
    vkCmdBeginRendering(cmd, &rendering);

    VkViewport viewport{0, 0, static_cast<float>(extent.width), static_cast<float>(extent.height),
                        0, 1};
    VkRect2D scissor{{0, 0}, extent};
    vkCmdSetViewport(cmd, 0, 1, &viewport);
    vkCmdSetScissor(cmd, 0, 1, &scissor);
    vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, pipeline.pipeline);
    VkDeviceSize offset = 0;
    vkCmdBindVertexBuffers(cmd, 0, 1, &vertexBuffer.buffer, &offset);

    float aspect = static_cast<float>(extent.width) / static_cast<float>(extent.height);
    Mat4 viewProjection = perspective(0.8f, aspect, 0.1f, 100.0f) *
                          lookAt({0, 3.0f, 5.5f}, {0, 0.3f, 0});

    drawMesh(cmd, pipeline.layout, viewProjection, scale(1), {0.15f, 0.42f, 0.17f},
             0, groundVertexCount);
    drawMesh(cmd, pipeline.layout, viewProjection, rotateY(t * 0.6f), {0.90f, 0.35f, 0.05f},
             groundVertexCount, cubeVertexCount);
    // The small cube circles the big one and spins on its own axis.
    float orbit = t * 0.7f;
    Mat4 small = translate({1.4f * std::cos(orbit), 0, 1.4f * std::sin(orbit)}) *
                 rotateY(t * 2.0f) * scale(0.4f);
    drawMesh(cmd, pipeline.layout, viewProjection, small, {0.03f, 0.12f, 0.85f},
             groundVertexCount, cubeVertexCount);

    vkCmdEndRendering(cmd);
}

static VkCommandPool createCommandPool(const Gpu& gpu) {
    VkCommandPoolCreateInfo info{
        .sType = VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO,
        .flags = VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT,
        .queueFamilyIndex = gpu.queueFamily,
    };
    VkCommandPool pool;
    VK_CHECK(vkCreateCommandPool(gpu.device, &info, nullptr, &pool));
    return pool;
}

static VkCommandBuffer createCommandBuffer(const Gpu& gpu, VkCommandPool pool) {
    VkCommandBufferAllocateInfo info{
        .sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO,
        .commandPool = pool,
        .level = VK_COMMAND_BUFFER_LEVEL_PRIMARY,
        .commandBufferCount = 1,
    };
    VkCommandBuffer cmd;
    VK_CHECK(vkAllocateCommandBuffers(gpu.device, &info, &cmd));
    return cmd;
}

static void beginOneTime(VkCommandBuffer cmd) {
    VkCommandBufferBeginInfo info{
        .sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO,
        .flags = VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT,
    };
    VK_CHECK(vkBeginCommandBuffer(cmd, &info));
}

// ---------------------------------------------------------------- Screenshot

static void screenshot(const Gpu& gpu, const Buffer& vertexBuffer, const char* path) {
    const VkExtent2D extent{1280, 720};
    const VkFormat format = VK_FORMAT_R8G8B8A8_SRGB;

    Image color = createImage(gpu, extent, format,
                              VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT,
                              VK_IMAGE_ASPECT_COLOR_BIT);
    Image depth = createImage(gpu, extent, depthFormat,
                              VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT,
                              VK_IMAGE_ASPECT_DEPTH_BIT);
    Pipeline pipeline = createPipeline(gpu, format);
    const VkDeviceSize size = VkDeviceSize{extent.width} * extent.height * 4;
    Buffer readback = createBuffer(gpu, size, VK_BUFFER_USAGE_TRANSFER_DST_BIT);
    VkCommandPool pool = createCommandPool(gpu);
    VkCommandBuffer cmd = createCommandBuffer(gpu, pool);

    beginOneTime(cmd);
    recordScene(cmd, pipeline, vertexBuffer, color.image, color.view, depth, extent, 1.0f);
    transition(cmd, color.image, VK_IMAGE_ASPECT_COLOR_BIT,
               VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
               VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
               VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT,
               VK_PIPELINE_STAGE_2_COPY_BIT, VK_ACCESS_2_TRANSFER_READ_BIT);
    VkBufferImageCopy region{
        .imageSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1},
        .imageExtent = {extent.width, extent.height, 1},
    };
    vkCmdCopyImageToBuffer(cmd, color.image, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
                           readback.buffer, 1, &region);
    // Make the copied pixels visible to the CPU.
    VkMemoryBarrier2 toHost{
        .sType = VK_STRUCTURE_TYPE_MEMORY_BARRIER_2,
        .srcStageMask = VK_PIPELINE_STAGE_2_COPY_BIT,
        .srcAccessMask = VK_ACCESS_2_TRANSFER_WRITE_BIT,
        .dstStageMask = VK_PIPELINE_STAGE_2_HOST_BIT,
        .dstAccessMask = VK_ACCESS_2_HOST_READ_BIT,
    };
    VkDependencyInfo dependency{
        .sType = VK_STRUCTURE_TYPE_DEPENDENCY_INFO,
        .memoryBarrierCount = 1,
        .pMemoryBarriers = &toHost,
    };
    vkCmdPipelineBarrier2(cmd, &dependency);
    VK_CHECK(vkEndCommandBuffer(cmd));

    VkCommandBufferSubmitInfo cmdInfo{
        .sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_SUBMIT_INFO,
        .commandBuffer = cmd,
    };
    VkSubmitInfo2 submit{
        .sType = VK_STRUCTURE_TYPE_SUBMIT_INFO_2,
        .commandBufferInfoCount = 1,
        .pCommandBufferInfos = &cmdInfo,
    };
    VK_CHECK(vkQueueSubmit2(gpu.queue, 1, &submit, VK_NULL_HANDLE));
    VK_CHECK(vkQueueWaitIdle(gpu.queue));

    void* mapped = nullptr;
    VK_CHECK(vkMapMemory(gpu.device, readback.memory, 0, size, 0, &mapped));
    const auto* pixels = static_cast<const unsigned char*>(mapped);
    std::FILE* file = std::fopen(path, "wb");
    if (!file) {
        std::perror(path);
        std::exit(1);
    }
    std::fprintf(file, "P6\n%u %u\n255\n", extent.width, extent.height);
    for (VkDeviceSize i = 0; i < size; i += 4) std::fwrite(pixels + i, 1, 3, file);  // drop alpha
    if (std::fclose(file) != 0) {
        std::perror(path);
        std::exit(1);
    }

    vkDestroyCommandPool(gpu.device, pool, nullptr);
    destroyBuffer(gpu, readback);
    vkDestroyPipeline(gpu.device, pipeline.pipeline, nullptr);
    vkDestroyPipelineLayout(gpu.device, pipeline.layout, nullptr);
    destroyImage(gpu, depth);
    destroyImage(gpu, color);
}

// ---------------------------------------------------------------- Window

struct Swapchain {
    VkSwapchainKHR swapchain = VK_NULL_HANDLE;
    VkExtent2D extent{};
    std::vector<VkImage> images;
    std::vector<VkImageView> views;
    std::vector<VkSemaphore> renderDone;  // one per image: presentation waits on it
    Image depth;
};

static void destroySwapchain(const Gpu& gpu, Swapchain& sc) {
    for (VkSemaphore semaphore : sc.renderDone) vkDestroySemaphore(gpu.device, semaphore, nullptr);
    for (VkImageView view : sc.views) vkDestroyImageView(gpu.device, view, nullptr);
    if (sc.depth.image) destroyImage(gpu, sc.depth);
    if (sc.swapchain) vkDestroySwapchainKHR(gpu.device, sc.swapchain, nullptr);
    sc = {};
}

static VkSemaphore createSemaphore(const Gpu& gpu) {
    VkSemaphoreCreateInfo info{.sType = VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO};
    VkSemaphore semaphore;
    VK_CHECK(vkCreateSemaphore(gpu.device, &info, nullptr, &semaphore));
    return semaphore;
}

// (Re)builds everything that depends on the window size. Leaves the swapchain empty
// while the window is minimised.
static void createSwapchain(const Gpu& gpu, SDL_Window* window, VkSurfaceFormatKHR format,
                            Swapchain& sc) {
    VK_CHECK(vkDeviceWaitIdle(gpu.device));
    destroySwapchain(gpu, sc);

    VkSurfaceCapabilitiesKHR caps;
    VK_CHECK(vkGetPhysicalDeviceSurfaceCapabilitiesKHR(gpu.physical, gpu.surface, &caps));
    VkExtent2D extent = caps.currentExtent;
    if (extent.width == UINT32_MAX) {  // the surface lets us choose
        int width = 0, height = 0;
        SDL_GetWindowSizeInPixels(window, &width, &height);
        extent.width = std::clamp(static_cast<uint32_t>(width), caps.minImageExtent.width,
                                  caps.maxImageExtent.width);
        extent.height = std::clamp(static_cast<uint32_t>(height), caps.minImageExtent.height,
                                   caps.maxImageExtent.height);
    }
    if (extent.width == 0 || extent.height == 0) return;

    uint32_t imageCount = caps.minImageCount + 1;
    if (caps.maxImageCount) imageCount = std::min(imageCount, caps.maxImageCount);

    VkSwapchainCreateInfoKHR info{
        .sType = VK_STRUCTURE_TYPE_SWAPCHAIN_CREATE_INFO_KHR,
        .surface = gpu.surface,
        .minImageCount = imageCount,
        .imageFormat = format.format,
        .imageColorSpace = format.colorSpace,
        .imageExtent = extent,
        .imageArrayLayers = 1,
        .imageUsage = VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT,
        .imageSharingMode = VK_SHARING_MODE_EXCLUSIVE,
        .preTransform = caps.currentTransform,
        .compositeAlpha = VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR,
        .presentMode = VK_PRESENT_MODE_FIFO_KHR,  // vsync, always available
        .clipped = VK_TRUE,
    };
    VK_CHECK(vkCreateSwapchainKHR(gpu.device, &info, nullptr, &sc.swapchain));
    sc.extent = extent;

    VK_CHECK(vkGetSwapchainImagesKHR(gpu.device, sc.swapchain, &imageCount, nullptr));
    sc.images.resize(imageCount);
    VK_CHECK(vkGetSwapchainImagesKHR(gpu.device, sc.swapchain, &imageCount, sc.images.data()));
    for (VkImage image : sc.images) {
        sc.views.push_back(createView(gpu, image, format.format, VK_IMAGE_ASPECT_COLOR_BIT));
        sc.renderDone.push_back(createSemaphore(gpu));
    }
    sc.depth = createImage(gpu, extent, depthFormat, VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT,
                           VK_IMAGE_ASPECT_DEPTH_BIT);
    std::fprintf(stderr, "swapchain: %ux%u\n", extent.width, extent.height);
}

static VkSurfaceFormatKHR chooseFormat(const Gpu& gpu) {
    uint32_t count = 0;
    VK_CHECK(vkGetPhysicalDeviceSurfaceFormatsKHR(gpu.physical, gpu.surface, &count, nullptr));
    std::vector<VkSurfaceFormatKHR> formats(count);
    VK_CHECK(vkGetPhysicalDeviceSurfaceFormatsKHR(gpu.physical, gpu.surface, &count, formats.data()));
    for (const VkSurfaceFormatKHR& f : formats)
        if (f.format == VK_FORMAT_B8G8R8A8_SRGB &&
            f.colorSpace == VK_COLOR_SPACE_SRGB_NONLINEAR_KHR)
            return f;
    return formats.at(0);
}

// What one frame needs while the GPU may still be working on the previous one.
struct Frame {
    VkCommandBuffer cmd;
    VkSemaphore imageReady;
    VkFence done;
};

static void run(const Gpu& gpu, SDL_Window* window, const Buffer& vertexBuffer) {
    VkSurfaceFormatKHR format = chooseFormat(gpu);
    Pipeline pipeline = createPipeline(gpu, format.format);
    Swapchain sc;
    createSwapchain(gpu, window, format, sc);

    VkCommandPool pool = createCommandPool(gpu);
    std::array<Frame, 2> frames;
    for (Frame& frame : frames) {
        frame.cmd = createCommandBuffer(gpu, pool);
        frame.imageReady = createSemaphore(gpu);
        VkFenceCreateInfo info{
            .sType = VK_STRUCTURE_TYPE_FENCE_CREATE_INFO,
            .flags = VK_FENCE_CREATE_SIGNALED_BIT,  // so the first wait returns at once
        };
        VK_CHECK(vkCreateFence(gpu.device, &info, nullptr, &frame.done));
    }

    size_t current = 0;
    bool running = true;
    bool stale = false;  // the swapchain no longer matches the window
    while (running) {
        SDL_Event event;
        while (SDL_PollEvent(&event)) {
            if (event.type == SDL_EVENT_QUIT) running = false;
            if (event.type == SDL_EVENT_KEY_DOWN && event.key.key == SDLK_ESCAPE) running = false;
            if (event.type == SDL_EVENT_WINDOW_PIXEL_SIZE_CHANGED) stale = true;
        }
        if (!running) break;

        if (stale || !sc.swapchain) {
            createSwapchain(gpu, window, format, sc);
            stale = false;
            if (!sc.swapchain) {  // minimised
                SDL_Delay(50);
                continue;
            }
        }

        Frame& frame = frames[current];
        VK_CHECK(vkWaitForFences(gpu.device, 1, &frame.done, VK_TRUE, UINT64_MAX));

        uint32_t index = 0;
        VkResult result = vkAcquireNextImageKHR(gpu.device, sc.swapchain, UINT64_MAX,
                                                frame.imageReady, VK_NULL_HANDLE, &index);
        if (result == VK_ERROR_OUT_OF_DATE_KHR) {
            stale = true;
            continue;
        }
        if (result != VK_SUBOPTIMAL_KHR) VK_CHECK(result);
        VK_CHECK(vkResetFences(gpu.device, 1, &frame.done));

        beginOneTime(frame.cmd);
        recordScene(frame.cmd, pipeline, vertexBuffer, sc.images[index], sc.views[index], sc.depth,
                    sc.extent, SDL_GetTicks() / 1000.0f);
        transition(frame.cmd, sc.images[index], VK_IMAGE_ASPECT_COLOR_BIT,
                   VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL, VK_IMAGE_LAYOUT_PRESENT_SRC_KHR,
                   VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
                   VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT,
                   VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT, 0);
        VK_CHECK(vkEndCommandBuffer(frame.cmd));

        VkSemaphoreSubmitInfo wait{
            .sType = VK_STRUCTURE_TYPE_SEMAPHORE_SUBMIT_INFO,
            .semaphore = frame.imageReady,
            .stageMask = VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
        };
        VkSemaphoreSubmitInfo signal{
            .sType = VK_STRUCTURE_TYPE_SEMAPHORE_SUBMIT_INFO,
            .semaphore = sc.renderDone[index],
            .stageMask = VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
        };
        VkCommandBufferSubmitInfo cmdInfo{
            .sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_SUBMIT_INFO,
            .commandBuffer = frame.cmd,
        };
        VkSubmitInfo2 submit{
            .sType = VK_STRUCTURE_TYPE_SUBMIT_INFO_2,
            .waitSemaphoreInfoCount = 1,
            .pWaitSemaphoreInfos = &wait,
            .commandBufferInfoCount = 1,
            .pCommandBufferInfos = &cmdInfo,
            .signalSemaphoreInfoCount = 1,
            .pSignalSemaphoreInfos = &signal,
        };
        VK_CHECK(vkQueueSubmit2(gpu.queue, 1, &submit, frame.done));

        VkPresentInfoKHR present{
            .sType = VK_STRUCTURE_TYPE_PRESENT_INFO_KHR,
            .waitSemaphoreCount = 1,
            .pWaitSemaphores = &sc.renderDone[index],
            .swapchainCount = 1,
            .pSwapchains = &sc.swapchain,
            .pImageIndices = &index,
        };
        result = vkQueuePresentKHR(gpu.queue, &present);
        if (result == VK_ERROR_OUT_OF_DATE_KHR || result == VK_SUBOPTIMAL_KHR) stale = true;
        else VK_CHECK(result);

        current = (current + 1) % frames.size();
    }

    VK_CHECK(vkDeviceWaitIdle(gpu.device));
    for (Frame& frame : frames) {
        vkDestroyFence(gpu.device, frame.done, nullptr);
        vkDestroySemaphore(gpu.device, frame.imageReady, nullptr);
    }
    vkDestroyCommandPool(gpu.device, pool, nullptr);
    destroySwapchain(gpu, sc);
    vkDestroyPipeline(gpu.device, pipeline.pipeline, nullptr);
    vkDestroyPipelineLayout(gpu.device, pipeline.layout, nullptr);
}

// ---------------------------------------------------------------- Main

int main(int argc, char** argv) {
    const char* screenshotPath = nullptr;
    if (argc == 3 && std::strcmp(argv[1], "--screenshot") == 0) {
        screenshotPath = argv[2];
    } else if (argc != 1) {
        std::fprintf(stderr, "usage: %s [--screenshot <file.ppm>]\n", argv[0]);
        return 2;
    }

    // A screenshot never starts SDL's video system, so it works with no display.
    SDL_Window* window = nullptr;
    if (!screenshotPath) {
        if (!SDL_Init(SDL_INIT_VIDEO)) fail("SDL_Init");
        window = SDL_CreateWindow("cube (C++)", 1280, 720,
                                  SDL_WINDOW_VULKAN | SDL_WINDOW_RESIZABLE |
                                      SDL_WINDOW_HIGH_PIXEL_DENSITY);
        if (!window) fail("SDL_CreateWindow");
    }

    Gpu gpu;
    createInstance(gpu, window != nullptr);
    if (window && !SDL_Vulkan_CreateSurface(window, gpu.instance, nullptr, &gpu.surface))
        fail("SDL_Vulkan_CreateSurface");
    createDevice(gpu);

    std::vector<Vertex> vertices = buildVertices();
    VkDeviceSize vertexBytes = vertices.size() * sizeof(Vertex);
    Buffer vertexBuffer = createBuffer(gpu, vertexBytes, VK_BUFFER_USAGE_VERTEX_BUFFER_BIT);
    void* mapped = nullptr;
    VK_CHECK(vkMapMemory(gpu.device, vertexBuffer.memory, 0, vertexBytes, 0, &mapped));
    std::memcpy(mapped, vertices.data(), vertexBytes);
    vkUnmapMemory(gpu.device, vertexBuffer.memory);

    if (screenshotPath) screenshot(gpu, vertexBuffer, screenshotPath);
    else run(gpu, window, vertexBuffer);

    destroyBuffer(gpu, vertexBuffer);
    destroyGpu(gpu);
    if (window) SDL_DestroyWindow(window);
    SDL_Quit();
    return 0;
}
