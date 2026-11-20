// Overlord.exe.unpacked.exe .rdata @ 0xA5E1C8, vs_2_0, compiled by FUN_004124F0
// Passthrough vertex shader for a screen-space textured quad.
struct VS_INPUT
{
    float4 Pos : POSITION;
    float2 UV  : TEXCOORD0;
};

struct VS_OUTPUT
{
    float4 Pos  : POSITION;
    float2 Tex0 : TEXCOORD0;
};

VS_OUTPUT main(VS_INPUT In)
{
    VS_OUTPUT Out = (VS_OUTPUT)0;
    Out.Pos  = In.Pos;
    Out.Tex0 = In.UV;
    return Out;
}
