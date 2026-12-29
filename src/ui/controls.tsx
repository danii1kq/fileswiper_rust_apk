import { fontScale, Image, reduceMotion, Text, token, View } from "nsh";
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

const icons={keep,mark,undo,back,tune,open,sheet,audio,arrow,locate};
type Glyph=keyof typeof icons;
export const motion={press:100,fade:140,exit:180};
export const duration=(ms:number)=>reduceMotion()?0:ms;

type Ink="primary"|"foreground"|"muted-foreground"|"primary-foreground"|"mark-foreground"|"danger-foreground";
export function Icon(p:{name:Glyph; ink?:Ink; large?:boolean}) {
  return <Image src={icons[p.name]} accessibilityElementsHidden fadeDuration={0}
    class={p.large?"w-14 h-14":"w-6 h-6"} style={{tintColor:token(p.ink ?? "foreground")}}/>;
}

const tones={
  primary:["bg-primary","primary-foreground"], mark:["bg-mark","mark-foreground"],
  quiet:["bg-muted","foreground"], plain:["bg-background","foreground"], danger:["bg-danger","danger-foreground"],
} as const;
export function Action(p:{
  label:string; press:()=>void; tone?:keyof typeof tones; icon?:Glyph;
  compact?:boolean; grow?:boolean; disabled?:boolean; hint?:string; id?:string; accessibleName?:string;
}) {
  const ink=()=>tones[p.tone ?? "quiet"][1];
  return <Button testID={p.id} accessibilityLabel={p.accessibleName ?? p.label} accessibilityHint={p.hint}
    disabled={p.disabled} onPress={p.press}
    class={`flex-row items-center justify-center gap-2 rounded-full active:opacity-70 disabled:opacity-40 focus-visible:border-2 focus-visible:border-primary ${tones[p.tone ?? "quiet"][0]} ${p.compact?"min-w-12 min-h-12 px-3":"min-h-14 px-3 py-3"} ${p.grow?"flex-1":""}`}
    style={{transitionProperty:"opacity",transitionDuration:duration(motion.press)}}>
    <If when={p.icon && (p.compact || !p.grow || fontScale()<=1.1)}>
      <Icon name={p.icon!} ink={ink()}/>
    </If>
    <If when={!p.compact}>
      <Text class={`text-center text-base font-semibold text-${ink()}`} style={{flexShrink:1}}>{p.label}</Text>
    </If>
  </Button>;
}

export function Title(p:{text:string; large?:boolean}) {
  return <Text class={`font-bold text-foreground ${p.large?"text-[34px] leading-[39px]":"text-[22px] leading-[28px]"}`}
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
export function Row(p:{label:string; detail?:string; selected?:boolean; disabled?:boolean; press:()=>void}) {
  return <Button onPress={p.press} selected={p.selected} disabled={p.disabled} accessibilityLabel={p.label}
    class="flex-row items-center gap-3 min-h-14 py-3 border-b border-border active:bg-muted focus-visible:bg-muted disabled:opacity-50">
    <View class="flex-1">
      <Text class={p.selected?"text-base font-semibold text-primary":"text-base text-foreground"}>{p.label}</Text>
      <If when={p.detail}>{detail=><Note text={detail()}/>}</If>
    </View>
    <If when={p.selected}><Icon name="keep" ink="primary"/></If>
  </Button>;
}
