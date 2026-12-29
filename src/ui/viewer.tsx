import { Image, reduceMotion, resource, Scroll, signal, Text, Video, View, type ScrollRef } from "nsh";
import { type FileRow, type Source, type ViewerPage, location, size } from "../session";
import { Action, duration, enterPage, Icon, motion, Note, Title } from "./controls";

function Picture(p:{data:string; name:string}) {
  let scroll:ScrollRef|undefined;
  const zoomed=signal(false), bounds=signal({width:0,height:0});
  return <View class="flex-1 gap-2">
    <View class="flex-1 bg-stage overflow-hidden rounded-[24px]" onLayout={e=>bounds.set(e.bounds.size)}>
      <Scroll ref={node=>{scroll=node;}} maximumZoomScale={5} centerContent class="flex-1"
        onScroll={e=>zoomed.set(e.zoomScale>1.01)}>
        <Image src={p.data} accessibilityLabel={p.name} fadeDuration={duration(motion.fade)}
          style={{width:bounds().width,height:bounds().height,objectFit:"contain"}}/>
      </Scroll>
    </View>
    <Action label={zoomed()?"Вписать":"Увеличить"} press={()=>{
      scroll?.zoomTo({scale:zoomed()?1:2,animated:!reduceMotion()});
      zoomed.set(!zoomed());
    }}/>
  </View>;
}

function Playback(p:{data:string; audio:boolean; manual:()=>Promise<boolean>; failed:()=>void}) {
  const started=signal(false), opening=signal(false);
  async function play() {
    if (p.data) return started.set(true);
    if (opening()) return;
    opening.set(true);
    try {
      if (!await p.manual()) p.failed();
    } catch { p.failed(); }
    finally { opening.set(false); }
  }
  return <View class="flex-1 bg-stage justify-center rounded-[24px] overflow-hidden">
    <If when={p.data}>
      <Video src={p.data} class="flex-1" controls={started()} paused={!started()} onError={p.failed} style={{objectFit:"contain"}}/>
    </If>
    <If when={started()} else={
      <View class="gap-4 items-center p-4">
        <If when={p.audio}><Icon name="audio" large ink="primary"/></If>
        <Action tone="primary" label={p.audio?"Воспроизвести аудио":"Воспроизвести видео"} disabled={opening()} press={()=>void play()}/>
      </View>
    }>
      <Note text="Коснитесь плеера для управления"/>
    </If>
  </View>;
}

export function Viewer(p:{
  source:Source; rev:number; item:FileRow; back:()=>void; external:()=>void; folder:()=>void;
}) {
  const page=signal(0), failed=signal(false);
  const reveal=enterPage();
  const result=resource(()=>({rev:p.rev,index:p.item.index,page:page()}),async key=>{
    const raw=await p.source.inspect(key.rev,key.index,key.page);
    return raw ? JSON.parse(raw) as ViewerPage : null;
  });
  const content=()=>!result.loading() && !result.error() && !failed() ? result() : null;
  return <View class="flex-1 gap-3 pb-2" style={reveal.style}>
    <View class="flex-row items-center gap-2 pt-2">
      <Action compact icon="back" label="Назад" press={p.back}/>
      <View class="flex-1 gap-1">
        <Text class="text-base font-bold text-foreground" style={{numberOfLines:1,textOverflow:"ellipsis-middle"}}>{p.item.name}</Text>
        <Note single text={`${size(p.item.size)}  ·  ${location(p.item)}`}/>
      </View>
      <Action compact tone="tint" icon="locate" label="Показать в папке" press={p.folder}/>
      <Action compact tone="surface" icon="open" label="Открыть в другом приложении" hint="Передать доступ на чтение одного файла" press={p.external}/>
    </View>
    <If when={content()} else={
      <Scroll class="flex-1" contentStyle={{flexGrow:1}}>
        <View class="flex-1 justify-center gap-3">
          <If when={result.loading()} else={
            <View class="gap-3 bg-card rounded-[24px] p-4">
              <Icon name="sheet" large ink="primary"/>
              <Title text="Просмотр недоступен"/>
              <Note text="Проверьте доступ к файлу. Для некоторых форматов нужен другой просмотрщик."/>
              <If when={page()>0}><Action label="К первой странице" press={()=>page.set(0)}/></If>
              <Action tone="primary" label="Открыть в другом приложении" icon="open" press={p.external}/>
              <Action label="Показать в папке" icon="locate" press={p.folder}/>
            </View>
          }><Note text="Открываем файл…"/></If>
        </View>
      </Scroll>
    }>{file=>
      <View class="flex-1 gap-2">
        <If when={file().kind==="image" || file().kind==="pdf"}>
          <Picture data={file().data} name={p.item.name}/>
        </If>
        <If when={file().kind==="pdf" && file().pages>1}>
          <View class="flex-row items-center justify-between gap-2">
            <Action compact icon="back" label="Предыдущая страница" disabled={!page()} press={()=>page.set(page()-1)}/>
            <Note text={`Страница ${page()+1} из ${file().pages}`}/>
            <Action compact icon="arrow" label="Следующая страница" disabled={page()+1>=file().pages} press={()=>page.set(page()+1)}/>
          </View>
        </If>
        <If when={file().kind==="text"}>
          <Scroll class="flex-1 bg-card rounded-[22px]">
            <Text class="text-base leading-6 text-foreground p-4">{file().data || "Пустой файл"}</Text>
          </Scroll>
          <If when={file().truncated}><Note text="Показаны первые 128 КБ текста."/></If>
        </If>
        <If when={file().kind==="video" || file().kind==="audio"}>
          <Playback data={file().data} audio={file().kind==="audio"} failed={()=>failed.set(true)}
            manual={()=>p.source.playSelected(p.rev,p.item.index)}/>
        </If>
      </View>
    }</If>
  </View>;
}
