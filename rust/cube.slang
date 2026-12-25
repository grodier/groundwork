// `to_light` is the direction toward the light in the model's own space, so it can be
// compared with the vertex normals directly.
struct PushData { column_major float4x4 mvp; float4 color; float4 to_light; };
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
    float diffuse = max(dot(normalize(input.normal), push.to_light.xyz), 0.0);
    // The constant part keeps faces turned away from the light from going black.
    float brightness = 0.25 + 0.75 * diffuse;
    return float4(push.color.rgb * brightness, 1.0);
}
