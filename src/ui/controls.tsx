import { createMotion, effect, fontScale, Image, reduceMotion, Text, token, View } from "nsh";
import { Button } from "nsh/base";
import keep from "./keep.svg";
import mark from "./mark.svg";
import undo from "./undo.svg";
import back from "./back.svg";
import tune from "./tune.svg";
import open from "./open.svg";
import sheet from "./sheet.svg";
import audio from "./audio.svg";
import arrow from "./arrow.svg";
import locate from "./locate.svg";

import photo from "./photo.svg";
import video from "./video.svg";
import all from "./all.svg";
import expand from "./expand.svg";
import logo from "./logo.svg";
import prints from "./prints.svg";

const icons={keep,mark,undo,back,tune,open,document:sheet,sheet,audio,arrow,locate,photo,video,all,expand};
type Glyph=keyof typeof icons;
export const motion={press:115,fade:160,exit:205};
export const duration=(ms:number)=>reduceMotion()?0:ms;

export function enterPage() {
  return createMotion({enter:{
    keyframes:{translateY:[16,0],opacity:[.45,1]},duration:255,easing:[.18,.8,.23,1],
  }});
}

export const pressStyle=()=>({
  transitionProperty:"transform, opacity", transitionDuration:duration(motion.press),
  transitionTimingFunction:"ease-out" as const,
});
export const pressed=()=>({transform:[{scale:reduceMotion()?1:.965}],opacity:.8});

export function Brand() {
  return <View class="flex-row gap-2 items-center">
    <Image src={logo} accessibilityElementsHidden fadeDuration={0} class="w-10 h-10"/>
    <Title text="FileSwiper"/>
  </View>;
}

export function Prints(p:{width:number;height:number}) {
  const art=createMotion({enter:{
    keyframes:{translateY:[22,-4,0],rotate:[-13,3,0],scale:[.78,1.04,1],opacity:[.2,1,1]},
    duration:510,easing:"easeOut",
  }});
  return <View style={art.style}>
    <Image src={prints} accessibilityElementsHidden fadeDuration={0}
      style={{width:p.width,height:p.height,objectFit:"contain"}}/>
  </View>;
}

export function Tray(p:{count:number;busy:boolean;press:()=>void}) {
  const bump=createMotion();
  let last=p.count;
  effect(()=>{
    if (last===p.count) return;
    last=p.count;
    void bump.play({keyframes:{scale:[1,1.14,.98,1],rotate:[0,6,-2,0]},duration:300,easing:"easeOut"});
  });
  return <View style={bump.style}>
    <Action icon="mark" tone={p.count?"mark":"surface"} label={String(p.count)}
      accessibleName={`К удалению: ${p.count}`} disabled={p.busy || !p.count} press={p.press} id="tray"/>
  </View>;
}

export function Check() {
  const pop=createMotion({enter:{keyframes:{scale:[.5,1.12,1],opacity:[0,1,1]},duration:235,easing:"easeOut"}});
  return <View class="w-7 h-7 rounded-full bg-primary items-center justify-center" style={pop.style}>
    <Icon name="keep" ink="primary-foreground" small/>
  </View>;
}

type Ink="cover"|"keep-foreground"|"on-cover"|"primary"|"foreground"|"muted-foreground"|"primary-foreground"|"mark-foreground"|"danger-foreground";
export function Icon(p:{name:Glyph; ink?:Ink; large?:boolean; small?:boolean}) {
  return <Image src={icons[p.name]} accessibilityElementsHidden fadeDuration={0}
    class={p.large?"w-14 h-14":p.small?"w-5 h-5":"w-6 h-6"} style={{tintColor:token(p.ink ?? "foreground")}}/>;
}

const tones={
  primary:["bg-primary","primary-foreground"], mark:["bg-mark","mark-foreground"],
  keep:["bg-keep","keep-foreground"], tint:["bg-tint","primary"], surface:["bg-card","foreground"],
  quiet:["bg-muted","foreground"], plain:["bg-background","foreground"], danger:["bg-danger","danger-foreground"],
} as const;
export function Action(p:{
  label:string; press:()=>void; tone?:keyof typeof tones; icon?:Glyph;
  compact?:boolean; grow?:boolean; disabled?:boolean; hint?:string; id?:string; accessibleName?:string;
}) {
  const ink=()=>tones[p.tone ?? "quiet"][1];
  return <Button testID={p.id} accessibilityLabel={p.accessibleName ?? p.label} accessibilityHint={p.hint}
    disabled={p.disabled} onPress={p.press}
    class={`flex-row items-center justify-center gap-2 rounded-[20px] disabled:opacity-50 focus-visible:border-2 focus-visible:border-primary ${tones[p.tone ?? "quiet"][0]} ${p.compact?"min-w-12 min-h-12 px-3":"min-h-14 px-3 py-3"} ${p.grow?"flex-1":""}`}
    style={pressStyle()} activeStyle={pressed()}>
    <If when={p.icon && (p.compact || !p.grow || fontScale()<=1.1)}>
      <Icon name={p.icon!} ink={ink()}/>
    </If>
    <If when={!p.compact}>
      <Text class={`text-center text-base font-semibold text-${ink()}`} style={{flexShrink:1}}>{p.label}</Text>
    </If>
  </Button>;
}

export function Title(p:{text:string; large?:boolean}) {
  return <Text class={`font-bold text-foreground ${p.large?"text-[32px] leading-[37px]":"text-[22px] leading-[28px]"}`}
    style={{letterSpacing:p.large?-1.1:-.5}}>{p.text}</Text>;
}
export function Note(p:{text:string; single?:boolean}) {
  return <Text class="text-sm leading-5 text-muted-foreground"
    style={{numberOfLines:p.single?1:undefined}}>{p.text}</Text>;
}
export function Heading(p:{text:string; back:()=>void; busy:boolean}) {
  return <View class="flex-row items-center gap-3 py-2">
    <Action compact icon="back" label="Назад" press={p.back} disabled={p.busy}/>
    <View class="flex-1"><Title text={p.text}/></View>
  </View>;
}
export function Row(p:{label:string; icon?:Glyph; detail?:string; selected?:boolean; disabled?:boolean; press:()=>void}) {
  return <Button onPress={p.press} selected={p.selected} disabled={p.disabled} accessibilityLabel={p.label}
    class={`flex-row items-center gap-3 min-h-14 px-4 py-2 rounded-[18px] focus-visible:border-2 focus-visible:border-primary disabled:opacity-50 ${p.selected?"bg-tint":"bg-card"}`}
    style={pressStyle()} activeStyle={pressed()}>
    <If when={p.icon}>{icon=><Icon name={icon()} ink={p.selected?"primary":"muted-foreground"}/>}</If>
    <View class="flex-1">
      <Text class={p.selected?"text-base font-semibold text-primary":"text-base text-foreground"}>{p.label}</Text>
      <If when={p.detail}>{detail=><Note text={detail()}/>}</If>
    </View>
    <If when={p.selected}><Check/></If>
  </Button>;
}
