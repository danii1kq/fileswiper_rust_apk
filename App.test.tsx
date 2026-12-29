import { expect, open, test } from "nsh/test";
import { size, swipe } from "./src/session";

const entry="./src/test/ReviewApp.tsx";
const phone={width:390,height:844,reducedMotion:true};

test("размеры и пороги свайпа",()=>{
  expect(size(1520000000)).toBe("1,5 ГБ");
  expect(swipe(95,0,390)).toBe(null);
  expect(swipe(-180,150,390)).toBe(null);
  expect(swipe(-180,0,390)).toBe("mark");
  expect(swipe(180,0,390)).toBe("keep");
});

test("без разрешения видны только варианты доступа",async()=>{
  const app=await open("./App.tsx",phone);
  await app.waitFor("Дать доступ ко всем файлам");
  expect(app.texts()).not.toContain("Демо на 20 файлах");
  expect(app.texts()).not.toContain("Порядок и доступ");
  expect(app.layout("label:Выбрать вручную")?.clipped).toBe(false);
  await app.press("Дать доступ ко всем файлам");
  await app.waitFor("Не удалось открыть разрешения. Проверьте настройки Android.");
  await app.press("Выбрать вручную");
  await app.waitFor("Не удалось прочитать файлы. Выберите до 200 файлов за раз.");
});

test("первая карточка сразу, защита от короткого жеста и отмена",async()=>{
  const app=await open(entry,phone);
  await app.waitFor("Первый.jpg");
  expect(app.texts()).not.toContain("Сначала крупные");
  await app.drag("id:card",{x:38,y:0});
  await app.waitFor("Первый.jpg");
  await app.drag("id:card",{x:-165,y:0});
  await app.waitFor("Второй.mp4");
  await app.press("label:Отменить шаг");
  await app.waitFor("Первый.jpg");
  await app.drag("id:card",{x:170,y:0});
  await app.waitFor("Второй.mp4");
});

test("отмена подтверждения и снятие отметки сохраняют оригинал",async()=>{
  const app=await open(entry,phone);
  await app.waitFor("Убрать");
  await app.press("Убрать");
  await app.waitFor("Второй.mp4");
  await app.press("id:tray");
  await app.waitFor("К удалению");
  await app.press("Продолжить");
  await app.waitFor("Переместить в корзину");
  await app.press("Отмена");
  await app.waitFor("К удалению");
  await app.press("label:Оставить Первый.jpg");
  await app.waitFor("Второй.mp4");
  expect(app.texts()).toContain("0");
});

test("подтверждение отправляет ровно проверенный список",async()=>{
  const app=await open(entry,{...phone,colorScheme:"dark"});
  await app.waitFor("Убрать");
  await app.press("Убрать");
  await app.waitFor("Второй.mp4");
  await app.press("Убрать");
  await app.waitFor("Пропуск");
  await app.press("id:tray");
  await app.waitFor("38 МБ");
  await app.press("Продолжить");
  await app.waitFor("Переместить в корзину");
  await app.press("Переместить в корзину");
  await app.waitFor("В корзине: 2");
  await app.press("Готово");
  await app.waitFor("Третий.pdf");
});

test("узкий экран, крупный текст и скрытие в фоне",async()=>{
  const app=await open(entry,{width:320,height:690,fontScale:1.3,reducedMotion:true});
  await app.waitFor("Первый.jpg");
  for (const name of ["Оставить","Убрать","Отменить шаг"]) {
    const bounds=app.layout(`label:${name}`);
    expect((bounds?.height ?? 0)>=48).toBe(true);
    expect(bounds?.clipped).toBe(false);
  }
  await app.setLifecycle("background");
  expect(app.texts()).not.toContain("Первый.jpg");
  await app.setLifecycle("active");
  await app.waitFor("Первый.jpg");
  await app.press("label:Подробнее");
  await app.waitFor("Сведения");
  await app.press("label:Назад");
  await app.waitFor("Убрать");
});

test("параметры открываются только по нажатию",async()=>{
  const app=await open(entry,phone);
  await app.waitFor("Первый.jpg");
  await app.press("label:Порядок и доступ");
  await app.waitFor("Показывать");
  await app.press("Видео");
  await app.waitFor("Второй.mp4");
  await app.press("label:Порядок и доступ");
  await app.waitFor("Сначала новые");
  await app.press("Сначала новые");
  await app.waitFor("Второй.mp4");
});

test("в альбомной ориентации карточка и кнопки помещаются вместе",async()=>{
  const app=await open(entry,{width:740,height:360,reducedMotion:true});
  await app.waitFor("Первый.jpg");
  const stage=app.layout("id:card");
  const keep=app.layout("label:Оставить");
  expect(stage?.clipped).toBe(false);
  expect((stage?.height ?? 0)>160).toBe(true);
  expect(keep?.clipped).toBe(false);
  await app.press("Оставить");
  await app.waitFor("Второй.mp4");
});

test("экран доступа помещается на небольшом телефоне",async()=>{
  const app=await open("./App.tsx",{width:360,height:640,colorScheme:"dark",reducedMotion:true});
  await app.waitFor("Дать доступ ко всем файлам");
  expect(app.layout("label:Дать доступ ко всем файлам")?.clipped).toBe(false);
  expect(app.layout("label:Выбрать вручную")?.clipped).toBe(false);
});

test("ручной пропуск не добавляет файл в корзину",async()=>{
  const app=await open(entry,phone);
  await app.waitFor("Первый.jpg");
  await app.press("Оставить");
  await app.waitFor("Второй.mp4");
  await app.press("Оставить");
  await app.waitFor("Пропуск");
  await app.drag("id:card",{x:-160,y:0});
  await app.waitFor("Всё просмотрено");
  expect(app.texts()).not.toContain("Проверить список");
  await app.press("Отменить шаг");
  await app.waitFor("Третий.pdf");
});
