#include "example_input.hlsli"

cbuffer example_cb_data : register(b0)
{
	float4x4 viewport_transform;
};

example_ps_input main(example_vs_input input)
{
	example_ps_input output;
	output.position = mul(float4(input.position, 1.0f), viewport_transform);
	const float4 color = float4(input.color.rgb, input.color_alpha);
	output.color = color;
	return output;
}
