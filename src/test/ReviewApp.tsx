import { mount } from "nsh";
import { FileSwiper } from "../FileSwiper";
import { fixture } from "./fixture";

mount(()=><FileSwiper library={fixture()}/>);
