type Card={name:string,image:string};
export type Profile={
 format:"taigars-profile-1", name:string, start:number[],end:number[],accent:number[],
 avatar:string,banner:string,bio:string,pin?:Card,favorites:Card[],characters:Card[],
 taste?:{titles:number,episodes:number,genres:[string,number][]},
 collections:{name:string,items:Card[]}[]
};
function invalid():never{throw Error("Choose the JSON file from Profile → Share profile → Export for web. Never upload a backup.");}
function text(v:unknown,limit:number){
 if(typeof v!=="string"||v.length>limit*2)invalid();
 return Array.from(v).slice(0,limit).join("");
}
function art(v:unknown){
 if(!v)return "";
 const url=text(v,512);
 return /^https:\/\/s4\.anilist\.co\/file\/anilistcdn\/[a-zA-Z0-9_./-]+$/.test(url)&&!url.includes("..")?url:"";
}
function count(v:unknown){
 if(typeof v!=="number"||!Number.isSafeInteger(v)||v<0)invalid();
 return v;
}
function array(v:unknown,max:number):unknown[]{
 if(v===undefined)return [];
 if(!Array.isArray(v)||v.length>max)invalid();
 return v;
}
function record(v:unknown):Record<string,unknown>{
 if(!v||typeof v!=="object"||Array.isArray(v))invalid();
 return v as Record<string,unknown>;
}
function color(v:unknown){
 const rgb=array(v,3).map(count);
 if(rgb.length!==3||rgb.some(n=>n>255))invalid();
 return rgb;
}
function card(v:unknown){
 const item=record(v);
 return {name:text(item.name,160),image:art(item.image)};
}
export function readProfile(input:unknown):Profile{
 const v=record(input);
 if(v.format!=="taigars-profile-1"||"settings" in v||"anime_list" in v)invalid();
 const name=text(v.name,60).trim();
 if(!name)invalid();
 const t=v.taste?record(v.taste):null;
 return {format:v.format,name,start:color(v.start),end:color(v.end),accent:color(v.accent),avatar:art(v.avatar),banner:art(v.banner),
 bio:text(v.bio??"",2500),pin:v.pin?card(v.pin):undefined,
 favorites:array(v.favorites,24).map(card),characters:array(v.characters,16).map(card),
 taste:t?{titles:count(t.titles),episodes:count(t.episodes),genres:array(t.genres,6).map(pair=>{
 const [g,n]=array(pair,2);return [text(g,64),count(n)] as [string,number]})}:undefined,
 collections:array(v.collections,6).map(o=>{const c=record(o);return {name:text(c.name,80),items:array(c.items,12).map(card)}})};
}
