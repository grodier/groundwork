struct PushData { column_major float4x4 mvp; float4 color; };
[[vk::push_constant]] ConstantBuffer<PushData> push;

[shader("vertex")]
float4 vertexMain(float3 position : POSITION) : SV_Position
{
    return mul(push.mvp, float4(position, 1.0));
}

[shader("fragment")]
float4 fragmentMain() : SV_Target
{
    return push.color;
}
