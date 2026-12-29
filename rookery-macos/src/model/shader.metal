#include <metal_stdlib>
using namespace metal;

struct Vertex {
    packed_float3 position;
    packed_float3 normal;
    packed_float2 uv;
    packed_float3 color;
};

struct Camera {
    float4 place[3];
    float4 turn[3];
};

struct Surface {
    float4 position [[position]];
    float3 seen;
    float3 normal;
    float3 color;
    float2 uv [[centroid_no_perspective]];
};

vertex Surface model_vertex(uint number [[vertex_id]],
                            constant Vertex *vertices [[buffer(0)]],
                            constant Camera &camera [[buffer(1)]]) {
    Vertex corner = vertices[number];
    float4 point = float4(float3(corner.position), 1);
    float3 normal = corner.normal;
    float3x3 turn = transpose(float3x3(camera.turn[0].xyz, camera.turn[1].xyz, camera.turn[2].xyz));
    Surface out;
    out.position = float4(dot(camera.place[0], point), dot(camera.place[1], point), dot(camera.place[2], point), 1);
    out.seen = turn * point.xyz;
    out.normal = turn * normal;
    out.color = corner.color;
    out.uv = corner.uv;
    return out;
}

float3 to_linear(float3 value) {
    return select(pow((value + 0.055) / 1.055, 2.4), value / 12.92, value <= 0.04045);
}

float3 to_srgb(float3 value) {
    value = saturate(value);
    return select(1.055 * pow(value, 1.0 / 2.4) - 0.055, value * 12.92, value <= 0.0031308);
}

fragment float4 model_fragment(Surface in [[stage_in]],
                               constant float4 &tint [[buffer(0)]],
                               constant float &hole_below [[buffer(1)]],
                               texture2d<float> skin [[texture(0)]]) {
    constexpr sampler repeating(filter::linear, mip_filter::linear, address::repeat, max_anisotropy(4));
    float4 texel = skin.sample(repeating, in.uv);
    float3 face = cross(dfdx(in.seen), dfdy(in.seen));
    if (texel.a * tint.a < hole_below) {
        discard_fragment();
    }
    float3 color = in.color * tint.rgb * to_linear(texel.rgb / max(texel.a, 0.001));
    float3 normal = length_squared(in.normal) > 0.000001 ? in.normal : face;
    normal = normalize(normal);
    normal = normal.z < 0 ? -normal : normal;
    float facing = max(dot(normal, normalize(float3(-0.4, 0.65, 0.65))), 0.0);
    return float4(to_srgb(color * (0.6 + 0.7 * facing)), 1);
}

struct Corner {
    float4 position [[position]];
    float2 at;
};

vertex Corner whole_vertex(uint number [[vertex_id]]) {
    float2 at = float2((number << 1) & 2, number & 2);
    Corner out;
    out.position = float4(at.x * 2 - 1, 1 - at.y * 2, 0, 1);
    out.at = at;
    return out;
}

constant float3 LUMA = float3(0.299, 0.587, 0.114);
constexpr sampler smooth(filter::linear);

fragment float luma_fragment(Corner in [[stage_in]], texture2d<float> picture [[texture(0)]]) {
    return dot(picture.sample(smooth, in.at).rgb, LUMA);
}

fragment float2 chroma_fragment(Corner in [[stage_in]], texture2d<float> picture [[texture(0)]]) {
    float3 color = picture.sample(smooth, in.at).rgb;
    float luma = dot(color, LUMA);
    return float2(0.5 + (color.b - luma) / 1.772, 0.5 + (color.r - luma) / 1.402);
}
