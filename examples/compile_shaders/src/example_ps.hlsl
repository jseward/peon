#include "example_input.hlsli"

float4 main(example_ps_input input) : SV_TARGET 
{
	return input.color;
}
