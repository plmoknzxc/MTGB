Shader "MTGB/Themes/Crimson Crescent Idle"
{
    Properties
    {
        [PerRendererData] _MainTex ("Menu artwork", 2D) = "white" {}
    }
    SubShader
    {
        Tags { "Queue"="Transparent" "RenderType"="Transparent" "IgnoreProjector"="True" }
        Cull Off Lighting Off ZWrite Off ZTest [unity_GUIZTestMode]
        Blend SrcAlpha OneMinusSrcAlpha
        Pass
        {
            CGPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #pragma target 3.0
            #include "UnityCG.cginc"
            sampler2D _MainTex;
            struct Varyings
            {
                float4 position : SV_POSITION;
                float2 uv : TEXCOORD0;
                float4 pose : TEXCOORD1;
                float phase : TEXCOORD2;
                fixed4 tint : COLOR;
            };
            Varyings vert(appdata_full v)
            {
                Varyings o;
                o.position = UnityObjectToClipPos(v.vertex);
                o.uv = v.texcoord.xy;
                o.tint = v.color;
                float beat = _Time.y * (6.2831853 / 8.0);
                float breath = sin(2.0*beat) + 0.12*sin(4.0*beat-0.7);
                o.pose = float4(breath, sin(beat-0.35), sin(beat-0.85), sin(beat-1.15));
                o.phase = beat;
                return o;
            }

            // Smooth influence in the coordinates of the 836 x 470 composition sketch.
            float zone(float2 p, float2 center, float2 radius, float inner)
            {
                float2 q = (p-center)/radius;
                return 1.0-smoothstep(inner, 1.0, dot(q,q));
            }

            // Project a tapered helix onto the painting. Only the back half is
            // occluded where it crosses the shaft. The tip of the trail fades out.
            float3 filament(float along, float across, float radius, float turns, float phase, float occluder)
            {
                float angle = along*turns*6.2831853-phase;
                float depth = cos(angle);
                float edge = smoothstep(0.0,0.12,along)*(1.0-smoothstep(0.78,1.0,along));
                float visibility = lerp(smoothstep(occluder,occluder+1.3,abs(across))*0.53,1.0,
                                        smoothstep(-0.15,0.2,depth));
                float d = abs(across-radius*sin(angle));
                float width = lerp(0.36,0.86,depth*0.5+0.5);
                float core = 1.0-smoothstep(width*0.2,width+0.62,d);
                float glow = exp2(-0.82*d);
                float wave = 0.6+0.4*cos(along*8.0-phase);
                return edge*visibility*wave*(core*float3(0.94,0.43,0.36)+glow*float3(0.52,0.045,0.14));
            }

            float3 spellLight(float2 p, float phase)
            {
                float3 light = 0;
                if (p.x>422 && p.x<546 && p.y>31 && p.y<221)
                {
                    // The crystal sits above a bow. Follow the tilted staff
                    // from above the gripping hand into the crescent socket.
                    float t = (212.0-p.y)/158.0;
                    float axis = lerp(518.0,465.0,t)-2.2*sin(3.14*t);
                    float radius = lerp(5.0,24.0,saturate(t))*(0.9+0.1*cos(phase));
                    light += filament(t,p.x-axis,radius,2.15,phase,3.8);
                    float2 halo = p-float2(475,81);
                    float pulse = 0.50+0.36*cos(phase-0.6);
                    light += exp2(-0.17*length(halo))*float3(0.60,0.12,0.17)*pulse;
                }
                if (p.x>739 && p.x<834 && p.y>78 && p.y<201)
                {
                    // Lift the spiral from just above the fingers, then let
                    // its radius open and dissolve along the painted spell.
                    float t = (192.0-p.y)/91.0;
                    float axis = 769.0+27.0*t+11.0*sin(2.7*t);
                    float radius = 4.0+14.0*sin(2.4*saturate(t));
                    light += filament(t,p.x-axis,radius,1.52,phase+1.2,0.0);
                    [unroll] for(int j=0;j<4;j++)
                    {
                        float u = frac(phase/6.2831853+j*0.25);
                        float2 mote = float2(770+34*u+(5+9*u)*sin(11*u+j*2.4),190-92*u);
                        float2 delta = p-mote;
                        float spark = exp2(-2.6*length(delta*float2(1.35,0.76)));
                        light += spark*sin(3.14159*u)*float3(1.0,0.48,0.32);
                    }
                }
                return light;
            }
            fixed4 frag(Varyings i) : SV_Target
            {
                const float2 canvas = float2(836,470);
                float2 p = float2(i.uv.x, 1.0-i.uv.y)*canvas;
                // Turn the head as a single rigid shape around the collar.
                // Blend into the jacket, keeping both hands and the belt anchored.
                float head = zone(p,float2(643,100),float2(83,87),0.52);
                float shoulders = zone(p,float2(636,177),float2(96,63),0.22);
                float2 pivot = p-float2(643,155);
                float nod = 0.017*i.pose.y;
                float2 offset = head*(float2(-pivot.y,pivot.x)*nod + float2(1.3*i.pose.y,-1.45*i.pose.x));
                offset += shoulders*float2(1.1*i.pose.y,-1.85*i.pose.x)*(1.0-head);

                // Hair follows the turn with a lag. The mantle has a longer
                // lever arm: pin it at the waist and let the tips travel.
                float hair = zone(p,float2(567,185),float2(48,36),0.14)
                           + zone(p,float2(723,140),float2(48,32),0.13);
                offset += hair*float2(2.8,-2.2)*i.pose.z;
                float hem = zone(p,float2(492,400),float2(65,85),0.11)
                          + zone(p,float2(780,375),float2(48,91),0.12);
                offset += hem*float2(4.0,1.75)*i.pose.w;
                fixed4 color = tex2D(_MainTex,i.uv-offset*float2(1,-1)/canvas);
                float3 magic = spellLight(p,i.phase);
                color.rgb += magic / (1.0+magic) * (1.0-color.rgb*0.72);
                return color*i.tint;
            }
            ENDCG
        }
    }
}
