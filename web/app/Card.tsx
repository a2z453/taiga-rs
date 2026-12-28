import type {Profile} from "./model";
function Shelf({name,items}:{name:string,items:Profile["favorites"]}){
 if(!items.length)return null;
 return <section className="shelf"><h2>{name}</h2><div className="grid">{items.map((item,i)=><div key={i}>
 {item.image?<img src={item.image} alt="" loading="lazy" referrerPolicy="no-referrer"/>:<div className="initial">{item.name.slice(0,1)}</div>}
 <b>{item.name}</b></div>)}</div></section>
}
export default function Card({p}:{p:Profile}){
 const rgb=(a:number[])=>"rgb("+a.join(",")+")";
 return <article>
 <div className="banner" style={{background:"linear-gradient(115deg,"+rgb(p.start)+","+rgb(p.end)+")"}}>{p.banner&&<img referrerPolicy="no-referrer" alt="" src={p.banner}/>}</div>
 <div className="identity"><div className="avatar" style={{background:rgb(p.accent)}}>{p.avatar?<img alt="" src={p.avatar} referrerPolicy="no-referrer"/>:p.name.slice(0,1)}</div>
 <h1>{p.name}</h1>{p.taste&&<div className="stats"><b>{p.taste.titles} titles</b><b>{p.taste.episodes} episodes</b></div>}</div>
 {p.bio&&<p className="bio">{p.bio}</p>}
 {p.taste&&<div className="tags">{p.taste.genres.map(([g,n],i)=><span key={i}>{g} · {n}</span>)}</div>}
 {p.pin&&<Shelf name="In the spotlight" items={[p.pin]}/>}
 <Shelf name="Favorite anime" items={p.favorites}/><Shelf name="Favorite characters" items={p.characters}/>
 {p.collections.map((c,i)=><Shelf name={c.name} items={c.items} key={i}/>)}
 </article>
}
