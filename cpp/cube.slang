// toLight points from the surface to the light, in the mesh's own space, so the
// normals need no transform. Kept small: Vulkan only promises 128 bytes of push data.
struct PushData { column_major float4x4 mvp; float4 color; float4 toLight; };
[[vk::push_constant]] ConstantBuffer<PushData> push;

struct VertexOutput
{
    float4 position : SV_Position;
    float3 normal : NORMAL;
};

[shader("vertex")]
VertexOutput vertexMain(float3 position : POSITION, float3 normal : NORMAL)
{
    VertexOutput output;
    output.position = mul(push.mvp, float4(position, 1.0));
    output.normal = normal;
    return output;
}

[shader("fragment")]
float4 fragmentMain(VertexOutput input) : SV_Target
{
    float diffuse = max(dot(normalize(input.normal), push.toLight.xyz), 0.0);
    return float4(push.color.rgb * (0.2 + 0.8 * diffuse), 1.0);
}
