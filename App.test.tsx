import { expect, open, test } from "nsh/test";
import { controller, initial, type Model } from "./src/controller";
import { fileCount, periodName, size, releaseSpeed, swipe, type Source } from "./src/session";
import { fixture } from "./src/test/fixture";

test("размеры и пороги свайпа",()=>{
  expect(size(1520000000)).toBe("1,5 ГБ");
  expect(periodName("unknown")).toBe("Без даты");
  expect([1,3,11,14,21].map(fileCount).join(", ")).toBe("1 файл, 3 файла, 11 файлов, 14 файлов, 21 файл");
  const sample={time:0,last:0,velocity:0};
  releaseSpeed(sample,50,40);
  expect(swipe(50,0,390)).toBe(null);
  expect(swipe(50,0,390,releaseSpeed(sample,50,40))).toBe("keep");
  expect(swipe(50,0,390,releaseSpeed(sample,50,140))).toBe(null);
  releaseSpeed(sample,80,155);
  expect(swipe(55,0,390,releaseSpeed(sample,55,165))).toBe(null);
  expect(swipe(70,0,390)).toBe(null);
  expect(swipe(48,4,390,.8)).toBe("keep");
  expect(swipe(-48,4,390,-.8)).toBe("mark");
  expect(swipe(-48,4,390,.8)).toBe(null);
  expect(swipe(-35,2,390,-1.2)).toBe(null);
  expect(swipe(-180,150,390)).toBe(null);
  expect(swipe(-180,0,390)).toBe("mark");
  expect(swipe(180,0,390)).toBe("keep");
});

async function session(source:Source=fixture(),observe?:(next:Model)=>void) {
  let model:Model=initial;
  const host=controller(source,next=>{model=next;observe?.(next);},()=>{});
  await host.resume();
  return {host,view:()=>model,send:(action:string,index?:number)=>host.receive({action,index,rev:model.state.rev,period:""})};
}

test("подборка не меняется из-за старых или посторонних команд",async()=>{
  const {host,send,view}=await session();
  await send("open");
  const rev=view().state.rev;
  await send("mark",1);
  expect(view().state.current?.index).toBe(0);
  await send("mark",0);
  await host.receive({action:"mark",rev,index:1});
  await send("confirm");
  expect(view().state.current?.index).toBe(1);
  expect(view().state.markCount).toBe(1);
  await send("review");
  await send("continue");
  await send("confirm");
  expect(view().page).toBe("confirm");
  host.back();
  await host.confirm();
  expect(view().page).toBe("review");
  await send("unmark",0);
  expect(view().state.markCount).toBe(0);
  expect(view().page).toBe("deck");
});

test("только нативное подтверждение отправляет проверенный список",async()=>{
  const {host,send,view}=await session();
  await send("open");
  await send("mark",0);
  await send("mark",1);
  await send("mark",2);
  expect(view().state.markCount).toBe(2);
  await send("review");
  await send("continue");
  host.pause();
  await host.confirm();
  await host.resume();
  expect(view().page).toBe("review");
  await send("continue");
  await host.confirm();
  expect(view().state.confirmed).toBe(2);
  expect(view().page).toBe("result");
});

test("последний файл месяца открывает проверку, отмена возвращает к нему",async()=>{
  const {host,view,send}=await session();
  await host.receive({action:"open",period:"2026-01",rev:view().state.rev});
  await send("mark",0);
  expect(view().page).toBe("deck");
  await send("keep",1);
  expect(view().page).toBe("review");
  expect(view().state.markCount).toBe(1);
  await host.confirm();
  expect(view().page).toBe("review");
  host.back();
  expect(view().page).toBe("deck");
  await send("undo");
  expect(view().state.current?.index).toBe(1);
});

test("месяц без отметок завершается без пустой корзины",async()=>{
  const {host,view,send}=await session();
  await host.receive({action:"open",period:"2026-01",rev:view().state.rev});
  await send("keep",0);
  await send("keep",1);
  expect(view().page).toBe("deck");
  expect(view().state.current).toBe(null);
  expect(view().state.markCount).toBe(0);
});

test("в карточке открывается только оригинал текущего фото",async()=>{
  const source=fixture();
  source.preview=async()=>"data:image/jpeg;base64,thumbnail";
  let finish!:()=>void;
  const loaded=new Promise<void>(resolve=>{finish=resolve;});
  const {send,view}=await session(source,m=>{if(m.preview)finish();});
  await send("open");
  await loaded;
  expect(view().preview.startsWith("data:image/png")).toBe(true);
  await send("play",0);
  expect(view().playing).toBe(false);
  await send("keep",0);
  await send("play",0);
  expect(view().playing).toBe(false);
  await send("play",1);
  expect(view().playing).toBe(true);
  await send("keep",1);
  expect(view().playing).toBe(false);
});

test("под следующую карточку загружается одна миниатюра",async()=>{
  const source=fixture();
  let reads=0;
  source.preview=async(_,index)=>{
    reads++;
    return "data:image/jpeg;base64,"+index;
  };
  let finish!:()=>void;
  const loaded=new Promise<void>(resolve=>{finish=resolve;});
  const {send,view}=await session(source,m=>{if(m.nextPreview)finish();});
  await send("open");
  await loaded;
  expect(view().nextPreview).toBe("data:image/jpeg;base64,1");
  await send("keep",0);
  expect(view().preview).toBe("data:image/jpeg;base64,1");
  expect(view().nextPreview).toBe("");
  expect(reads).toBe(1);
});

test("плеер аудио закрывается при возврате из фона",async()=>{
  const source=fixture(), run=source.run;
  source.run=async(rev,cmd)=>{
    const state=JSON.parse(await run(rev,cmd));
    state.current.family="audio";
    return JSON.stringify(state);
  };
  const {send,host,view}=await session(source);
  await send("open");
  await send("play",0);
  expect(view().playing).toBe(true);
  host.pause();
  await host.resume();
  expect(view().playing).toBe(false);
  expect(view().state.cursor).toBe(0);
});

test("проводник и просмотр сохраняют текущий файл, в фоне команды блокируются",async()=>{
  const {host,send,view}=await session();
  await send("open");
  await send("folder",0);
  await send("inspect",0);
  await host.folder();
  expect(view().page).toBe("inspect");
  host.back();
  host.pause();
  await send("mark",0);
  await host.resume();
  expect(view().page).toBe("deck");
  expect(view().state.current?.index).toBe(0);
  expect(view().state.markCount).toBe(0);
  await send("keep",0);
  await send("undo");
  expect(view().state.current?.index).toBe(0);
});

test("ошибки запроса разрешений и ручного выбора не блокируют экран",async()=>{
  const {send,view}=await session();
  await send("request");
  expect(view().notice).toBe("Не удалось открыть разрешения. Проверьте настройки Android.");
  await send("pick");
  expect(view().notice).toBe("Не удалось прочитать файлы. Выберите до 200 файлов за раз.");
  expect(view().busy).toBe(false);
});

async function viewer(name:string) {
  const app=await open("./src/test/ViewerApp.tsx",{width:320,height:640,fontScale:1.3,reducedMotion:true});
  await app.press(name);
  await app.waitFor("label:Показать в папке");
  const folder=app.layout("label:Показать в папке");
  expect(folder?.clipped).toBe(false);
  expect((folder?.width ?? 0)>=48 && (folder?.height ?? 0)>=48).toBe(true);
  return app;
}

test("масштабирование фото",async()=>{
  const app=await viewer("Фото");
  await app.waitFor("Снято 01.01.2026, 08:42:17");
  await app.waitFor("Увеличить");
  await app.press("Увеличить");
  await app.waitFor("Вписать");
});
test("воспроизведение по нажатию",async()=>{
  const app=await viewer("Видео");
  await app.waitFor("Воспроизвести видео");
  await app.press("Воспроизвести видео");
  await app.waitFor("Коснитесь плеера для управления");
});
test("управление плеером на узком экране",async()=>{
  const app=await open("./src/test/ViewerApp.tsx",{width:320,height:450,fontScale:1.3});
  await app.press("Плеер");
  await app.waitFor("Пауза");
  for (const label of ["Пауза","Назад на 10 секунд","Вперёд на 10 секунд","Закрыть плеер"]) {
    const button=app.layout("label:"+label);
    expect(button?.clipped).toBe(false);
    expect((button?.height??0)>=48).toBe(true);
  }
  await app.press("Пауза");
  await app.waitFor("Продолжить");
  await app.press("Продолжить");
  await app.waitFor("Пауза");
});
test("страницы PDF",async()=>{
  const app=await viewer("PDF");
  await app.waitFor("Изменено 03.12.2025, 12:00:05");
  await app.waitFor("Страница 1 из 2");
  await app.press("label:Следующая страница");
  await app.waitFor("Страница 2 из 2");
  await app.press("label:Предыдущая страница");
  await app.waitFor("Страница 1 из 2");
});
test("текст с ограничением размера",async()=>{
  const app=await viewer("Текст");
  await app.waitFor("Добавлено 24.11.2025, 00:00:00");
  await app.waitFor("Текст заметки");
  expect(app.texts()).toContain("Показаны первые 128 КБ текста.");
});
test("неподдерживаемый архив",async()=>{
  const app=await viewer("Архив");
  await app.waitFor("Дата неизвестна");
  await app.waitFor("Просмотр недоступен");
});

test("решения сохраняются при смене фильтра, история отмены локальна",async()=>{
  const {host,view,send}=await session(fixture([{
    index:5,name:"Screenshot_20260203_121212_VeryLongApplicationName_001.png",
    month:"2026-02",family:"photo",album:"Screenshots",date:null,size:"123",canMark:true
  }]));
  const filter=(family:string)=>host.receive({action:"filter",family,sort:"oldest",rev:view().state.rev});
  await filter("photo,video");
  await send("open");
  await send("mark",0);
  await send("keep",1);
  host.back();
  await filter("photo");
  expect(view().state.current?.index).toBe(5);
  expect(view().state.canUndo).toBe(false);
  await filter("all");
  expect(view().state.current?.index).toBe(2);
  expect(view().groups[0].done).toBe(2);
});

test("другая подборка не открывает чужие отметки",async()=>{
  const {host,view,send}=await session();
  await send("open");
  await send("mark",0);
  host.back();
  await host.receive({action:"open",period:"2025-12",rev:view().state.rev});
  await send("keep",2);
  expect(view().page).toBe("deck");
  expect(view().state.scopeCount).toBe(0);
  host.back();
  await send("review");
  expect(view().state.marks[0].index).toBe(0);
});

test("105 отметок, отмена 101 и проверка 99 плюс 5",async()=>{
  const source=fixture(Array.from({length:105},(_,i)=>({
    name:i+".jpg",index:i+5,month:"2026-02",family:"photo" as const,album:"Camera",date:null,size:"10",canMark:true
  })));
  const {host,view,send}=await session(source);
  await host.receive({action:"open",period:"2026-02",rev:view().state.rev});
  for(let i=0;i<105;i++) {
    await send("mark",i+5);
    if(i===100){
      expect(view().page).toBe("deck");
      expect(view().state.marks.length).toBe(0);
      await send("undo");
      await send("mark",i+5);
    }
  }
  expect(view().state.marks.length).toBe(100);
  await send("unmark",5);
  expect(view().state.marks.length).toBe(99);
  await send("continue");
  await host.confirm();
  expect(view().state.confirmed).toBe(99);
  expect(view().state.scopeCount).toBe(5);
  await send("nextBatch");
  expect(view().state.marks.length).toBe(5);
  expect(view().page).toBe("review");
});

test("просмотр из корзины проверяет группу и игнорирует опоздавшую картинку",async()=>{
  const source=fixture();
  const {host,view,send}=await session(source);
  await send("open");
  await send("mark",0);
  await send("review");
  await send("inspect",1);
  expect(view().page).toBe("review");
  let finish!:(image:string)=>void;
  source.preview=()=>new Promise<string>(resolve=>{finish=resolve;});
  const result=host.cover({action:"cover",index:0,rev:view().state.rev});
  await send("inspect",0);
  finish("data:image/png;base64,late");
  expect(await result).toBe("");
  expect(view().inspected?.index).toBe(0);
  host.back();
  expect(view().page).toBe("review");
  expect(view().state.marks[0].index).toBe(0);
  expect(view().state.current?.index).toBe(1);
});

test("продолжение после фильтра и перезапуска",async()=>{
  const source=fixture();
  const {host,view,send}=await session(source);
  await host.receive({action:"filter",family:"photo,video",sort:"shuffle",rev:view().state.rev});
  await host.receive({action:"open",period:"2026-01",rev:view().state.rev});
  await send("keep",1);
  host.back();
  await host.receive({action:"filter",family:"audio",sort:"oldest",rev:view().state.rev});
  const restored=await session(source);
  await restored.send("resume");
  expect(restored.view().state.current?.index).toBe(0);
  expect(restored.view().state.sort).toBe("shuffle");
  expect(restored.view().state.family).toBe("photo,video");
  await restored.send("keep",0);
  expect(restored.view().state.resume).toBe(null);
});

test("отказ проводника не обрывает загрузку фотографии",async()=>{
  const source=fixture();
  const run=source.run;
  source.run=async(rev,request)=>{
    if (request.startsWith("folder:")) throw Error("unavailable");
    return run(rev,request);
  };
  let complete!:(value:string)=>void, finish!:()=>void;
  const shown=new Promise<void>(resolve=>{finish=resolve;});
  source.inspect=()=>new Promise<string>(resolve=>{complete=resolve;});
  const {send,view}=await session(source,m=>{if(m.preview)finish();});
  await send("open");
  await send("folder",0);
  expect(view().notice.startsWith("Не удалось")).toBe(true);
  complete(JSON.stringify({kind:"image",data:"data:image/png;base64,ready",pages:1}));
  await shown;
  expect(view().loadingPreview).toBe(false);
  await send("folder",0);
  expect(view().state.markCount).toBe(0);
  await send("keep",0);
  expect(view().preview).toBe("");
});
