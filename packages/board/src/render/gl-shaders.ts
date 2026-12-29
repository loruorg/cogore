/**
 * Scene shaders. Instances are six texels: geometry, style, color, texture rect, motion and
 * paint owner (state slot, role, segment index, blur). Per-object state lives in a separate
 * texture, so gauges, failures, queues and settles never rebuild instance data.
 */
export const sceneVertex = `#version 300 es
precision highp float;
uniform sampler2D instances;
uniform highp usampler2D visibleInstances;
uniform sampler2D nodeState;
vec4 record(int i) { return texelFetch(instances,ivec2(i%1024,i/1024),0); }
vec4 state(int slot,int k) { int i=slot*6+k; return texelFetch(nodeState,ivec2(i%1024,i/1024),0); }
uniform vec2 viewport;
uniform vec3 camera;
uniform float sceneTime;
uniform vec3 linkHot;
uniform vec3 meterHot;
uniform vec3 meterWarn;
uniform vec3 maskColor;
out vec2 local;
out vec2 uv;
out vec3 triangleEdge;
flat out vec3 triangleBoundary;
flat out vec4 paint;
flat out vec4 shape;
flat out vec2 halfSize;
flat out vec4 motion;
flat out vec2 energy;
flat out vec2 effect;
float energyEase(float t) {
  // cubic-bezier(.16,1,.3,1): solve its x coordinate before evaluating y.
  float u=t;
  for(int i=0;i<5;i++) {
    float x=((.58*u-.06)*u+.48)*u;
    u=clamp(u-(x-t)/((1.74*u-.12)*u+.48),0.,1.);
  }
  return 1.-pow(1.-u,3.);
}
float rise(float start,float end,float t,float duration) {
  if(start<=-1e8) return 0.;
  float v=clamp((t-start)/duration,0.,1.);
  if(end>-1e8 && end>=start) v=min(v,1.-clamp((t-end)/duration,0.,1.));
  return v;
}
vec2 around(vec2 p,vec2 c,float s) { return c+(p-c)*s; }
void main() {
  int instance=int(texelFetch(visibleInstances,ivec2(gl_InstanceID%1024,gl_InstanceID/1024),0).r)*6;
  vec4 geometry=record(instance),style=record(instance+1),ink=record(instance+2),textureRect=record(instance+3);
  motion=record(instance+4);
  vec4 owner=record(instance+5);
  vec2 corner = vec2((gl_VertexID == 1 || gl_VertexID == 2 || gl_VertexID == 4) ? 1. : -1.,
    (gl_VertexID == 2 || gl_VertexID == 4 || gl_VertexID == 5) ? 1. : -1.);
  paint = ink;
  energy=vec2(0.);
  effect=vec2(0.);
  int role=int(owner.y+.5);
  vec2 offset=vec2(0.), screenOffset=vec2(0.), center=vec2(0.);
  float scale=1.;
  if(owner.x>=0.) {
    int slot=int(owner.x+.5);
    vec4 s0=state(slot,0),s1=state(slot,1),s2=state(slot,2),s3=state(slot,3),s4=state(slot,4),s5=state(slot,5);
    float t=sceneTime;
    float h=s0.w>0. ? clamp((t-s0.z)/s0.w,0.,1.) : 1.;
    float heat=mix(s0.x,s0.y,h*h*(3.-2.*h));
    float fail=rise(s2.x,s2.y,t,200.);
    float dim=rise(s3.y,s3.z,t,90.);
    float lift=s5.y>.5 ? 1. : (s5.x<=-1e8 ? 0. : 1.-clamp((t-s5.x)/120.,0.,1.));
    if(role==7) paint.rgb=mix(paint.rgb,linkHot,.55*heat);
    else if(role==9) {
      // Heat halo: the body keeps its color; a soft red light around it follows the load.
      float glow=smoothstep(.62,1.,heat);
      if(glow<=.003) { gl_Position=vec4(2.,2.,0.,1.); return; }
      paint.a*=.7*glow;
    } else if(role==10) paint.rgb=mix(paint.rgb,meterHot,smoothstep(.8,1.,heat));
    else if(role==11) {
      if(s1.y<0.) { gl_Position=vec4(2.,2.,0.,1.); return; }
    } else if(role==3) {
      if(s1.y<0.) { gl_Position=vec4(2.,2.,0.,1.); return; }
      float m=s1.w>0. ? clamp((t-s1.z)/s1.w,0.,1.) : 1.;
      float meter=mix(s1.x<0. ? s1.y : s1.x,s1.y,1.-pow(1.-m,3.));
      if(meter<=.002) { gl_Position=vec4(2.,2.,0.,1.); return; }
      geometry.zw=mix(geometry.xy,geometry.zw,meter);
      if(meter>=.995) paint.rgb=meterHot;
      else if(meter>=.8) paint.rgb=meterWarn;
    } else if(role==4) {
      float crack=rise(s2.x,s2.y,t,160.)*5.-owner.z;
      if(crack<=0.) { gl_Position=vec4(2.,2.,0.,1.); return; }
      geometry.zw=mix(geometry.xy,geometry.zw,min(crack,1.));
      fail=0.;
    } else if(role==5) {
      float level=s2.w>=s2.z ? s2.w : max(s2.w,s2.z-floor(max(0.,t-s3.x)/40.));
      if(owner.z>=level-.5) { gl_Position=vec4(2.,2.,0.,1.); return; }
    } else if(role==8) {
      if(lift<=0.) { gl_Position=vec4(2.,2.,0.,1.); return; }
      paint.a*=lift;
    }
    if(fail>0. && role!=7 && role!=8) {
      float luma=dot(paint.rgb,vec3(.2126,.7152,.0722));
      paint.rgb=mix(paint.rgb,mix(vec3(luma),maskColor,.35),fail);
    }
    if(dim>0. && (role==3 || role==6 || role==7)) paint.rgb=mix(paint.rgb,maskColor,.5*dim);
    if(role!=7) {
      center=s4.xy;
      float u=t-s3.w;
      if(s3.w>-1e8 && u>=0. && u<320.) scale=1.+.04*exp(-u/70.)*cos(6.2831853*u/260.);
      if(s5.x>-1e8) {
        float d=clamp((t-s5.x)/220.,0.,1.);
        offset=s4.zw*(d>=1. ? 0. : (1.+6.*d)*exp(-6.*d)*(1.-d));
      }
      screenOffset=role==8 ? vec2(1.,2.)*lift : vec2(-1.)*lift;
    }
  } else if(role==8) screenOffset=vec2(1.,2.);
  if(scale!=1.) {
    if(style.x==0.) { geometry.xy=around(geometry.xy,center,scale); geometry.zw=around(geometry.zw,center,scale); }
    else if(style.x==2.) {
      geometry.xy=around(geometry.xy,center,scale); geometry.zw=around(geometry.zw,center,scale);
      style.yz=around(style.yz,center,scale);
    } else {
      geometry.xy=around(geometry.xy,center,scale); geometry.zw*=scale;
      if(style.x!=3.) style.y*=scale;
    }
  }
  geometry.xy+=offset;
  if(style.x==0.) geometry.zw+=offset;
  if(style.x==2.) { geometry.zw+=offset; style.yz+=offset; }
  shape=style;
  triangleEdge=vec3(1.);
  triangleBoundary=textureRect.xyz;
  vec2 point;
  float aa = 1. / camera.z;
  if (style.x == 0.) {
    vec2 delta = geometry.zw - geometry.xy;
    float len = length(delta);
    vec2 tangent = len > .00001 ? delta / len : vec2(1.,0.);
    halfSize = vec2(len*.5,style.y*.5);
    // Energize heads and solder fills are at least 3 CSS px wide at every zoom.
    float grow=0.;
    if(style.w==2. && sceneTime<motion.x+280.) {
      energy=vec2(energyEase(clamp((sceneTime-motion.x)/280.,0.,1.))*motion.w,24./camera.z);
      grow=max(0.,1.6/camera.z-halfSize.y);
    } else if(style.w==2.) energy=vec2(motion.w,24./camera.z);
    if(style.w==1. && sceneTime<motion.x+210.) grow=max(0.,1.5/camera.z-halfSize.y);
    effect.y=grow;
    float extent=halfSize.y+grow;
    local = corner * vec2(halfSize.x+extent+aa,extent+aa);
    point = (geometry.xy + geometry.zw)*.5 + tangent*local.x + vec2(-tangent.y,tangent.x)*local.y;
  } else if (style.x == 2.) {
    point = gl_VertexID == 0 || gl_VertexID == 3 ? geometry.xy : gl_VertexID == 1 ? geometry.zw : style.yz;
    triangleEdge=gl_VertexID==0||gl_VertexID==3 ? vec3(1.,0.,0.) : gl_VertexID==1 ? vec3(0.,1.,0.) : vec3(0.,0.,1.);
    halfSize=vec2(0.); local=vec2(0.);
  } else {
    halfSize=geometry.zw*.5;
    float blur=style.x==4. ? style.z/camera.z : 0.;
    effect.y=blur;
    local=corner*(halfSize+(style.x == 3. ? 0. : style.x==4. ? blur*2.+aa : max(0.,style.z)*.5+aa));
    point=geometry.xy+halfSize+local;
  }
  uv=textureRect.xy+(corner*.5+.5)*textureRect.zw;
  point=point*camera.z+camera.xy+screenOffset;
  gl_Position=vec4(point.x/viewport.x*2.-1.,1.-point.y/viewport.y*2.,0.,1.);
}`;
export const sceneFragment = `#version 300 es
precision highp float;
in vec2 local;
in vec2 uv;
in vec3 triangleEdge;
flat in vec3 triangleBoundary;
flat in vec4 paint;
flat in vec4 shape;
flat in vec2 halfSize;
flat in vec4 motion;
flat in vec2 energy;
flat in vec2 effect;
uniform sampler2D atlas;
uniform float sceneTime;
uniform vec3 energyInk;
uniform vec3 camera;
out vec4 color;
float cover(float d) { float w=max(fwidth(d),.00001)*.5; return 1.-smoothstep(-w,w,d); }
// A hint glow breathes from 0.3 to 0.8. A reduced board passes a far time and holds 0.7.
float breathe() {
  float elapsed=sceneTime-motion.x;
  if(elapsed>1e8 || elapsed<0.) return .7;
  return .55-.25*cos(6.2831853*elapsed/motion.y);
}
void main() {
  float opacity=1.;
  vec3 ink=paint.rgb;
  if(shape.x==3.) opacity=texture(atlas,uv).a;
  else if(shape.x==2.) {
    vec3 edge=smoothstep(vec3(0.),max(fwidth(triangleEdge),vec3(.00001)),triangleEdge);
    edge=mix(vec3(1.),edge,triangleBoundary);
    opacity=min(edge.x,min(edge.y,edge.z));
  } else if(shape.x==4.) {
    // Soft rounded box: drag shadows and heat halos. The blur is in CSS px.
    vec2 k=abs(local)-halfSize+min(shape.y,min(halfSize.x,halfSize.y));
    float d=length(max(k,0.))+min(max(k.x,k.y),0.)-min(shape.y,min(halfSize.x,halfSize.y));
    float blur=max(effect.y,.0001);
    opacity=1.-smoothstep(-blur,blur,d);
  } else {
    float d;
    if(shape.x==0.) {
      float grow=effect.y;
      if(shape.w==1. && grow>0.) grow*=1.-smoothstep(90.,210.,sceneTime-motion.x);
      else if(shape.w==1.) grow=0.;
      d=length(vec2(max(abs(local.x)-halfSize.x-(shape.w==1. ? grow : 0.),0.),local.y))-halfSize.y-(shape.w==1. ? grow : 0.);
      opacity=cover(d);
      if(shape.w==4.) {
        // A soft glow stroke: full at the center line, clear at its edge.
        float soft=clamp(-d/max(halfSize.y,.0001),0.,1.);
        opacity=soft*soft*(3.-2.*soft)*breathe();
      } else if(shape.w==3.) {
        // March: an 8 px dash and a 6 px gap move along the stroke, one length per cycle.
        float along=(motion.z+local.x+halfSize.x)*camera.z;
        // A reduced board passes a far time: the dashes then stand still at phase 0.
        float elapsed=sceneTime-motion.x;
        elapsed=elapsed>1e8 ? 0. : max(0.,elapsed);
        float phase=mod(along-mod(elapsed,motion.y)/motion.y*14.,14.);
        float edge=max(fwidth(along),.0001);
        opacity*=smoothstep(-edge,edge,phase)*(1.-smoothstep(8.-edge,8.+edge,phase));
      } else if(shape.w==1. && sceneTime<motion.x+90.) {
        float progress=clamp((sceneTime-motion.x)/90.,0.,1.);
        float hx=halfSize.x+grow,hy=halfSize.y+grow;
        // The pad outline stays visible before its solder reaches this point.
        if(local.x+hx>progress*hx*2.) opacity*=smoothstep(hy-.8/camera.z,hy,abs(local.y));
      } else if(shape.w==2. && sceneTime<motion.x+480.) {
        float distance=clamp(motion.z+local.x+halfSize.x,0.,motion.w);
        // Invert y, then evaluate x, to fade each point after the head passes it.
        float u=1.-pow(max(0.,1.-distance/max(.001,motion.w)),1./3.);
        float arrival=motion.x+280.*(((.58*u-.06)*u+.48)*u);
        float fade=1.-clamp((sceneTime-arrival)/200.,0.,1.);
        if(sceneTime>=motion.x && distance<=energy.x) ink=mix(ink,energyInk,fade);
        if(sceneTime>=motion.x && sceneTime<motion.x+280.) {
          // The head is a short bright block that leads the colored line by its own length.
          float along=motion.z+local.x+halfSize.x;
          float ahead=max(along-energy.x-energy.y,energy.x-along);
          float head=cover(max(ahead,abs(local.y)-halfSize.y-effect.y));
          if(head>0.) { ink=mix(ink,energyInk,head); opacity=max(opacity,head); }
        }
      }
    } else {
      // Rounded box: a fill, or a stroke centered on the outline.
      float r=min(shape.y,min(halfSize.x,halfSize.y));
      vec2 k=abs(local)-halfSize+r;
      d=length(max(k,0.))+min(max(k.x,k.y),0.)-r;
      if(shape.z>=0.) d=abs(d)-shape.z*.5;
      opacity=cover(d);
      if(shape.w==4.) opacity*=breathe();
    }
  }
  opacity*=paint.a;
  color=vec4(ink*opacity,opacity);
}`;
