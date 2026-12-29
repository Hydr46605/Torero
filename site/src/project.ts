import cargo from '../../Cargo.toml?raw';
import logo from '../../assets/brand/originals/torero-16x9-nome.svg?raw';
import symbol from '../../assets/brand/originals/torero-simbolo-trasparente.svg?raw';

export const repo = 'https://github.com/Hydr46605/Torero';
export const docs = 'https://docs.rs/torero/latest/torero/';
export const version = cargo.match(/^version = "([^"]+)"/m)![1];

// Reuse the supplied outlines, without the banner's rectangular backdrop.
const withoutIds = (svg: string) => svg.replace(/ id="[^"]+"/g, '');
export const wordmark = withoutIds(logo.slice(logo.indexOf('<g id="monogramma"'), logo.lastIndexOf('</svg>')));
export const mark = withoutIds(symbol);
