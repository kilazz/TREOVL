// Overlord.exe.unpacked.exe .rdata @ 0xA5DDD0, ps_2_0, compiled by FUN_004124F0
// Textured quad multiplied by a fade factor.
sampler TextureS : register(s0);
float Fade : register(c0);

struct PS_INPUT
{
    float2 Tex0 : TEXCOORD0;
};

struct PS_OUTPUT
{
    float4 Color : COLOR;
};

PS_OUTPUT main(PS_INPUT In)
{
    PS_OUTPUT Out = (PS_OUTPUT)0;
    Out.Color = tex2D(TextureS, In.Tex0) * Fade;
    return Out;
}
