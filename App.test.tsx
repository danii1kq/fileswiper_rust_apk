import { expect, open, test } from "nsh/test";
import { controller, initial, type Model } from "./src/controller";
import { fileCount, periodName, size, swipe, type Source } from "./src/session";
import { fixture } from "./src/test/fixture";

test("размеры и пороги свайпа",()=>{
  expect(size(1520000000)).toBe("1,5 ГБ");
  expect(periodName("unknown")).toBe("Без даты");
  expect([1,3,11,14,21].map(fileCount).join(", ")).toBe("1 файл, 3 файла, 11 файлов, 14 файлов, 21 файл");
  expect(swipe(70,0,390)).toBe(null);
  expect(swipe(48,4,390,.8)).toBe("keep");
  expect(swipe(-48,4,390,-.8)).toBe("mark");
  expect(swipe(-48,4,390,.8)).toBe(null);
  expect(swipe(-35,2,390,-1.2)).toBe(null);
  expect(swipe(-180,150,390)).toBe(null);
  expect(swipe(-180,0,390)).toBe("mark");
  expect(swipe(180,0,390)).toBe("keep");
});

async function session(source:Source=fixture()) {
  let model:Model=initial;
  const host=controller(source,next=>{model=next},()=>{});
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
  expect(view().state.marks.length).toBe(1);
  await send("review");
  await send("continue");
  await send("confirm");
  expect(view().page).toBe("confirm");
  host.back();
  await host.confirm();
  expect(view().page).toBe("review");
  await send("unmark",0);
  expect(view().state.marks.length).toBe(0);
  expect(view().page).toBe("deck");
});

test("только нативное подтверждение отправляет проверенный список",async()=>{
  const {host,send,view}=await session();
  await send("open");
  await send("mark",0);
  await send("mark",1);
  await send("mark",2);
  expect(view().state.marks.length).toBe(2);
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
  expect(view().state.marks.length).toBe(0);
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
test("страницы PDF",async()=>{
  const app=await viewer("PDF");
  await app.waitFor("Страница 1 из 2");
  await app.press("label:Следующая страница");
  await app.waitFor("Страница 2 из 2");
  await app.press("label:Предыдущая страница");
  await app.waitFor("Страница 1 из 2");
});
test("текст с ограничением размера",async()=>{
  const app=await viewer("Текст");
  await app.waitFor("Текст заметки");
  expect(app.texts()).toContain("Показаны первые 128 КБ текста.");
});
test("неподдерживаемый архив",async()=>{
  const app=await viewer("Архив");
  await app.waitFor("Просмотр недоступен");
});
