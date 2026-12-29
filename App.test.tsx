import { expect, open, test } from "nsh/test";
import { swipe } from "./src/session";

test("жест требует достаточного горизонтального смещения", () => {
  expect(swipe(-89,0,300)).toBe(null);
  expect(swipe(-90,0,300)).toBe("mark");
  expect(swipe(145,120,300)).toBe(null);
  expect(swipe(144,0,600)).toBe("keep");
});

test("тренировка: просмотр, возврат, черновик и итог", async () => {
  const app = await open("./App.tsx",{width:390,height:844,reducedMotion:true});
  await app.waitFor("Попробовать 3 примера");
  await app.press("Попробовать 3 примера");
  await app.waitFor("Закат на озере.jpg");
  await app.press("label:Подробнее");
  await app.waitFor("Закат на озере.jpg");
  expect(app.texts()).not.toContain("Отметить");
  await app.press("Назад");
  await app.press("Отметить");
  await app.waitFor("Портрет у окна.jpg");
  await app.press("Пропустить");
  await app.waitFor("Прогулка по парку.jpg");
  await app.press("Назад на шаг");
  await app.waitFor("Портрет у окна.jpg");
  await app.press("Оставить");
  await app.waitFor("Прогулка по парку.jpg");
  await app.press("Пропустить");
  await app.waitFor("Тренировка завершена");
  await app.press("Проверить отметки");
  await app.waitFor("Отмечено: 1");
  await app.press("Снять");
  await app.waitFor("Отмечено: 0");
  await app.press("Вернуть отметку");
  await app.waitFor("Отмечено: 1");
  await app.press("Итоги");
  await app.waitFor("В черновике: 1. Файлы не изменены.");
  await app.press("Готово");
  await app.waitFor("Выбрать файлы");
});

test("демо: продолжение не теряет позицию", async () => {
  const app = await open("./App.tsx",{width:360,height:800,colorScheme:"dark"});
  await app.press("Демо на 20 файлах");
  await app.waitFor("Перемешать: 20");
  await app.press("Перемешать: 20");
  await app.waitFor("Все файлы · 1 из 20");
  await app.press("Оставить");
  await app.waitFor("Все файлы · 2 из 20");
  await app.press("Назад");
  await app.press("Продолжить: 2 из 20");
  await app.waitFor("Все файлы · 2 из 20");
  await app.press("Назад на шаг");
  await app.waitFor("Все файлы · 1 из 20");
});

test("месяцы, поиск, общие решения и защита альбома", async () => {
  const app = await open("./App.tsx",{width:390,height:900,reducedMotion:true});
  await app.press("Демо на 20 файлах");
  await app.waitFor("По месяцам");
  await app.press("По месяцам");
  await app.waitFor("Апрель 2026");
  await app.press("Апрель 2026");
  await app.press("Показать: 1");
  await app.waitFor("Закат на озере.jpg");
  await app.press("Оставить");
  await app.waitFor("Просмотр завершён");
  await app.press("Готово");
  await app.press("Альбомы");
  await app.type("label:Поиск","Отпуск");
  await app.waitFor("Отпуск 2025");
  expect(app.texts()).not.toContain("Семья");
  await app.press("Назад");
  await app.press("Настройки");
  await app.press("Защита альбомов");
  await app.type("label:Поиск","Семья");
  await app.press("Семья");
  await app.waitFor("Снять защиту");
});
