Shader "Hidden/MTGB/CardScanClarity"
{
    Properties { _MainTex ("Card scan", 2D) = "white" {} }
    SubShader
    {
        Cull Off ZWrite Off ZTest Always
        Pass
        {
            CGPROGRAM
            #pragma vertex vert_img
            #pragma fragment frag
            #include "UnityCG.cginc"

            sampler2D _MainTex;
            float4 _MainTex_TexelSize;
            float2 _SampleStep;

            half4 frag(v2f_img input) : SV_Target
            {
                float2 uv = input.uv;
                float2 stepUV = abs(_MainTex_TexelSize.xy) * _SampleStep;
                half4 c = tex2D(_MainTex, uv);
                half4 l = tex2D(_MainTex, uv - float2(stepUV.x, 0));
                half4 r = tex2D(_MainTex, uv + float2(stepUV.x, 0));
                half4 d = tex2D(_MainTex, uv - float2(0, stepUV.y));
                half4 u = tex2D(_MainTex, uv + float2(0, stepUV.y));
                // Keep transparent PNG edges and their hidden RGB out of the filter.
                if (min(c.a, min(min(l.a, r.a), min(u.a, d.a))) < .995h) return c;

                half3 lo = min(c.rgb, min(min(l.rgb, r.rgb), min(u.rgb, d.rgb)));
                half3 hi = max(c.rgb, max(max(l.rgb, r.rgb), max(u.rgb, d.rgb)));
                half3 luma = half3(.2126h, .7152h, .0722h);
                half contrast = dot(hi - lo, luma);
                half detail = dot(c.rgb - (l.rgb + r.rgb + d.rgb + u.rgb) * .25h, luma);
                // Steepen existing edges, without drawing a new light/dark rim.
                half gain = smoothstep(.012h, .09h, contrast);
                c.rgb = clamp(c.rgb + gain * detail, lo, hi);
                return c;
            }
            ENDCG
        }
    }
}
