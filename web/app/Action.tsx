"use client";
import {useState} from "react";
export default function Action({action,id}:{action:"follow"|"unfollow"|"post"|"remove",id?:string}){
 const [body,type]=useState("");
 const [msg,note]=useState("");
 const [busy,lock]=useState(false);
 async function submit(){
  if(action==="remove"&&!confirm("Delete this update?"))return;
  lock(true);
  try{
   const r=await fetch("/api/social",{method:"POST",headers:{"X-TaigaRS":"social","Content-Type":"application/json"},body:JSON.stringify({action,id,body})});
   if(!r.ok){note(r.status===429||r.status===409?await r.text():"Could not save. Refresh and check your account.");return;}
   location.reload();
  }catch{note("Could not reach the site.");}finally{lock(false);}
 }
 return <div>{action==="post"&&<textarea aria-label="Public update" placeholder="What are you watching?" maxLength={500} value={body} onChange={e=>type(e.target.value)}/>}
 <button className={action==="follow"||action==="post"?"btn":""} disabled={busy||action==="post"&&!body.trim()} onClick={submit}>{{follow:"Follow",unfollow:"Unfollow",post:"Post publicly",remove:"Delete update"}[action]}</button><span role="status">{msg}</span></div>;
}
