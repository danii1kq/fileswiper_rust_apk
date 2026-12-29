import { mount } from "nsh";
import { Library } from "fileswiper-native";
import { FileSwiper } from "./src/FileSwiper";

mount(() => <FileSwiper library={new Library()}/>);
