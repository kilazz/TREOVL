// Overlord.exe.unpacked.exe .rdata @ 0x9595D7, ps_2_0, compiled by FUN_00401A80
// Color conversion: 3 source textures + alpha from consts.x, color matrix tor/tog/tob.
sampler tex0 : register(s0);
sampler tex1 : register(s1);
sampler tex2 : register(s2);

float4 tor    : register(c0);
float4 tog    : register(c1);
float4 tob    : register(c2);
float4 consts : register(c3);

struct VS_OUT
{
    float2 T0 : TEXCOORD0;
};

float4 main(VS_OUT In) : COLOR
{
    float4 c;
    float4 p;
    c.x = tex2D(tex0, In.T0).x;
    c.y = tex2D(tex1, In.T0).x;
    c.z = tex2D(tex2, In.T0).x;
    c.w = consts.x;
    p.x = dot(tor, c);
    p.y = dot(tog, c);
    p.z = dot(tob, c);
    p.w = consts.w;
    return p;
}
