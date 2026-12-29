import { createMotion, fontScale, Image, reduceMotion, Text, token, View } from "nsh";
import { Button } from "nsh/base";
import back from "./back.svg";
import open from "./open.svg";
import sheet from "./sheet.svg";
import audio from "./audio.svg";
import arrow from "./arrow.svg";
import locate from "./locate.svg";

const icons={back,open,sheet,audio,arrow,locate};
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

type Ink="primary"|"foreground"|"muted-foreground"|"primary-foreground"|"danger-foreground";
export function Icon(p:{name:Glyph; ink?:Ink; large?:boolean; small?:boolean}) {
  return <Image src={icons[p.name]} accessibilityElementsHidden fadeDuration={0}
    class={p.large?"w-14 h-14":p.small?"w-5 h-5":"w-6 h-6"} style={{tintColor:token(p.ink ?? "foreground")}}/>;
}

const tones={
  primary:["bg-primary","primary-foreground"], tint:["bg-tint","primary"], surface:["bg-card","foreground"],
  quiet:["bg-muted","foreground"], plain:["bg-background","foreground"], danger:["bg-danger","danger-foreground"],
} as const;
export function Action(p:{
  label:string; press:()=>void; tone?:keyof typeof tones; icon?:Glyph;
  compact?:boolean; grow?:boolean; disabled?:boolean; hint?:string; id?:string; accessibleName?:string;
}) {
  const ink=()=>tones[p.tone ?? "quiet"][1];
  return <Button testID={p.id} accessibilityLabel={p.accessibleName ?? p.label} accessibilityHint={p.hint}
    disabled={p.disabled} onPress={p.press}
    class={`flex-row items-center justify-center gap-2 rounded-full disabled:opacity-50 focus-visible:border-2 focus-visible:border-primary ${tones[p.tone ?? "quiet"][0]} ${p.compact?"min-w-12 min-h-12 px-3":"min-h-14 px-3 py-3"} ${p.grow?"flex-1":""}`}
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
