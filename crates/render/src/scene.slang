static const float3 TO_SUN = float3(3, 6, 2) / 7;
static const float SUNLIGHT = 0.7;
static const float LIGHT_FROM_ALL_SIDES = 0.3;

[[vk::push_constant]]
ConstantBuffer<float4x4> clip_from_camera_relative;

struct Corner
{
    float3 position;
    float3 normal;
}

struct DrawnEntity
{
    float3 position_from_camera;
    float4 rotation;
    float3 size;
    float3 srgb_color;
}

struct Point
{
    float4 position : SV_Position;
    float3 normal;
    float3 color;
}

float3 rotate(float3 vector, float4 quaternion)
{
    float3 twice_cross = 2 * cross(quaternion.xyz, vector);
    return vector + quaternion.w * twice_cross + cross(quaternion.xyz, twice_cross);
}

float3 linear_from_srgb(float3 color)
{
    return select(color <= 0.04045, color / 12.92, pow((color + 0.055) / 1.055, 2.4));
}

[shader("vertex")]
Point vertex_main(Corner corner, DrawnEntity entity)
{
    float3 position = entity.position_from_camera
        + rotate(corner.position * entity.size, entity.rotation);
    Point point;
    point.position = mul(clip_from_camera_relative, float4(position, 1));
    point.normal = rotate(corner.normal, entity.rotation);
    point.color = linear_from_srgb(entity.srgb_color);
    return point;
}

[shader("fragment")]
float4 fragment_main(Point point) : SV_Target
{
    float facing_sun = max(dot(normalize(point.normal), TO_SUN), 0);
    return float4(point.color * (LIGHT_FROM_ALL_SIDES + SUNLIGHT * facing_sun), 1);
}
