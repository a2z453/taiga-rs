"use client";
import {useState} from "react";
import Card from "../Card";
import {readProfile,type Profile} from "../model";
export default function Manager({current}:{current:{slug:string,content:string}|null}){
 const [profile,set]=useState<Profile|null>(current?readProfile(JSON.parse(current.content)):null);
 const [slug,link]=useState(current?.slug);
 const [draft,preview]=useState<Profile|null>(null);
 const [msg,note]=useState("");
 const [busy,lock]=useState(false);
 async function save(remove=false){
  if(remove&&!confirm("Remove the profile, its public updates and followers? This disables the link permanently."))return;
  lock(true);
  try{
   const res=await fetch("/api/profile",{method:remove?"DELETE":"POST",headers:{"Content-Type":"application/json","X-TaigaRS":"profile"},body:remove?undefined:JSON.stringify(draft)});
   if(!res.ok)throw Error();
   const data=await res.json() as {slug?:string};link(data.slug);set(remove?null:draft);preview(null);note(remove?"Profile removed.":"Profile published.");
  }catch{note("Could not save changes. Refresh and check your sign-in.");}finally{lock(false);}
 }
 return <>
 {slug&&<div className="actions"><a className="btn" href={"/p/"+slug}>Open public profile</a><button disabled={busy} onClick={async()=>{try{await navigator.clipboard.writeText(location.origin+"/p/"+slug);note("Link copied.")}catch{note(location.origin+"/p/"+slug)}}}>Copy link</button><button disabled={busy} onClick={()=>save(true)}>Unpublish</button></div>}
 <section className="box"><h2>{slug?"Update your snapshot":"Create a public link"}</h2>
 <p>In TaigaRS, open <b>Profile › Share profile › Export for web</b>. Choose that JSON here. Never upload a backup.</p>
 <input type="file" accept=".json" disabled={busy} onChange={async e=>{
 const f=e.currentTarget.files?.[0];e.currentTarget.value="";preview(null);note("");if(!f)return;
 try{if(f.size>128000)throw Error();preview(readProfile(JSON.parse(await f.text())));}
 catch{note("Choose a TaigaRS profile export under 128 KB.");}
 }}/>
 <p>The preview runs in this browser. Artwork loads from AniList. Publishing makes the snapshot visible to anyone with the link. Local edits and privacy changes do not update it. Unpublish here to remove it.</p>
 {draft&&<div className="actions"><button disabled={busy} className="btn" onClick={()=>save()}>{slug?"Replace public profile":"Publish this profile"}</button><button disabled={busy} onClick={()=>preview(null)}>Cancel</button></div>}
 <strong role="status">{msg}</strong></section>
 {(draft||profile)&&<><h2>{draft?"Private preview":"Published snapshot"}</h2><Card p={(draft||profile)!}/></>}
 </>
}

