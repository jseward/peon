#ifndef __EXAMPLE_INPUT_HLSLI__
#define __EXAMPLE_INPUT_HLSLI__

struct example_vs_input
{
	float3 position : POSITION;
	float4 color : COLOR;	
	float color_alpha : TEXCOORD0;
};

struct example_ps_input
{
	float4 position : SV_POSITION;
	float4 color : COLOR;
};

#endif // __EXAMPLE_INPUT_HLSLI__