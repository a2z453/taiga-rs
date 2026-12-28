import {getChatGPTUser} from "../../chatgpt-auth";
import {getDb} from "@/db";
import {profiles,follows,posts} from "@/db/schema";
import {and,eq,desc,count} from "drizzle-orm";
export async function POST(req:Request){
 const u=await getChatGPTUser();
 if(!u)return new Response(null,{status:401});
 if(req.headers.get("origin")!==new URL(req.url).origin||req.headers.get("x-taigars")!=="social")return new Response(null,{status:403});
 if(Number(req.headers.get("content-length")??Infinity)>4096)return new Response(null,{status:413});
 const data=await req.json().catch(()=>null) as {action?:string,id?:string,body?:string}|null;
 if(!data)return new Response(null,{status:400});
 const db=getDb();
 const {action,id,body}=data;
 if(action==="follow"||action==="unfollow"){
  if(typeof id!=="string"||id.length!==36)return new Response(null,{status:400});
  if(action==="follow"){
   const [target]=await db.select({owner:profiles.owner}).from(profiles).where(eq(profiles.slug,id));
   if(!target||target.owner===u.userId)return new Response(null,{status:400});
   const [n]=await db.select({n:count()}).from(follows).where(eq(follows.viewer,u.userId));
   if(n.n>=500)return new Response("Following limit reached.",{status:409});
   await db.insert(follows).values({viewer:u.userId,target:id}).onConflictDoNothing();
  }else await db.delete(follows).where(and(eq(follows.viewer,u.userId),eq(follows.target,id)));
 }else{
  const [me]=await db.select({slug:profiles.slug}).from(profiles).where(eq(profiles.owner,u.userId));
  if(!me)return new Response(null,{status:403});
  if(action==="post"&&typeof body==="string"&&body.trim()&&body.length<=500){
   const [last]=await db.select({time:posts.created}).from(posts).where(eq(posts.author,me.slug)).orderBy(desc(posts.created)).limit(1);
   if(last&&Date.now()-last.time<15000)return new Response("Wait a few seconds before posting again.",{status:429});
   await db.insert(posts).values({id:crypto.randomUUID(),author:me.slug,body:body.trim(),created:Date.now()});
  }else if(action==="remove"&&typeof id==="string"){
   await db.delete(posts).where(and(eq(posts.author,me.slug),eq(posts.id,id)));
  }else return new Response(null,{status:400});
 }
 return new Response(null,{status:204});
}
