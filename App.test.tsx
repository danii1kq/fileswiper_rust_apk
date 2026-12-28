import { expect, open, test } from "nsh/test";

test("счётчик на Rust обновляет экран и сбрасывается", async () => {
  const app = await open("./App.tsx");
  expect(app.texts()).toContain("0");
  await app.press("+1");
  await app.press("+1");
  expect(app.texts()).toContain("2");
  await app.press("Сбросить");
  expect(app.texts()).toContain("0");
  await app.press("+1");
  expect(app.texts()).toContain("1");
});
