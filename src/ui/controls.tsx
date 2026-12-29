import { Image, reduceMotion, Text, token, View } from "nsh";
import { Button } from "nsh/base";
import keep from "./keep.svg";
import mark from "./mark.svg";
import undo from "./undo.svg";

const icons = {keep,mark,undo};
function Icon(p:{name:keyof typeof icons}) {
  return <Image src={icons[p.name]} class="w-5 h-5" accessibilityElementsHidden fadeDuration={0}
    style={{tintColor:token(p.name==="undo"?"foreground":p.name==="mark"?"mark-foreground":"keep-foreground")}}/>;
}

export const motion = { press: 120, fade: 160, exit: 180, undo: 200 };
export const duration = (ms: number) => reduceMotion() ? 0 : ms;

type Tone = "primary" | "mark" | "keep" | "quiet" | "plain";
const backgrounds = {
  primary: "bg-primary min-h-14", mark: "bg-mark", keep: "bg-keep",
  quiet: "bg-muted", plain: "bg-background",
};
const ink = {
  primary: "text-primary-foreground", mark: "text-mark-foreground",
  keep: "text-keep-foreground", quiet: "text-foreground", plain: "text-primary",
};

export function Action(p: {
  label: string; press: () => void; tone?: Tone; disabled?: boolean;
  id?: string; hint?: string; grow?: boolean; selected?: boolean; icon?:keyof typeof icons;
}) {
  return (
    <Button testID={p.id} accessibilityLabel={p.label} accessibilityHint={p.hint}
      selected={p.selected} disabled={p.disabled} onPress={p.press}
      class={`min-h-12 items-center justify-center rounded-2xl px-2 py-2 active:opacity-70 disabled:opacity-50 focus-visible:border-2 focus-visible:border-primary ${p.grow ? "flex-1" : ""} ${backgrounds[p.tone ?? "quiet"]}`}
      style={{transitionProperty:"background-color",transitionDuration:duration(motion.press)}}>
      <If when={p.icon}>{icon=><Icon name={icon()}/>}</If>
      <Text class={`text-center text-base font-semibold ${ink[p.tone ?? "quiet"]}`}>{p.label}</Text>
    </Button>
  );
}

export function Title(p: {text: string}) {
  return <Text class="text-[28px] leading-[34px] font-semibold text-foreground">{p.text}</Text>;
}

export function Note(p: {text: string}) {
  return <Text class="text-sm leading-5 text-muted-foreground">{p.text}</Text>;
}

export function Progress(p: {done: number; total: number}) {
  return <View class="h-1 rounded-full bg-muted overflow-hidden">
    <View class="h-1 bg-primary" style={{width:`${100 * p.done / Math.max(1,p.total)}%`}}/>
  </View>;
}

export function Row(p: {label: string; detail: string; press: () => void; done?: number; total?: number}) {
  return <Button onPress={p.press} accessibilityLabel={`${p.label}. ${p.detail}`}
    class="min-h-14 justify-center gap-1 py-3 border-b border-border active:bg-muted focus-visible:bg-muted">
    <Text class="text-base font-semibold text-foreground">{p.label}</Text>
    <Note text={p.detail}/>
    <If when={p.total}><Progress done={p.done ?? 0} total={p.total ?? 0}/></If>
  </Button>;
}
