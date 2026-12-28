import {getDb} from "@/db";
import {eq,and,desc,or,sql} from "drizzle-orm";
import {profiles,follows,posts} from "@/db/schema";
import {getChatGPTUser,chatGPTSignInPath} from "../chatgpt-auth";
import Action from "../Action";
export const dynamic="force-dynamic";
export default async function Feed(){
 const user=await getChatGPTUser();
 if(!user)return <main className="intro"><h1>Following</h1><p>Sign in to follow your friends from their profile links and read their updates.</p><a target="_top" href={chatGPTSignInPath("/feed")} className="btn">Sign in with ChatGPT</a></main>
 const db=getDb();
 const name=sql<string>`json_extract(${profiles.content},'$.name')`;
 const [me]=await db.select({slug:profiles.slug}).from(profiles).where(eq(profiles.owner,user.userId));
 const friends=await db.select({name,slug:profiles.slug}).from(follows).innerJoin(profiles,eq(follows.target,profiles.slug)).where(eq(follows.viewer,user.userId));
 const updates=await db.select({name,slug:profiles.slug,post:posts}).from(posts).innerJoin(profiles,eq(profiles.slug,posts.author))
 .leftJoin(follows,and(eq(follows.target,posts.author),eq(follows.viewer,user.userId)))
 .where(or(eq(profiles.owner,user.userId),eq(follows.viewer,user.userId))).orderBy(desc(posts.created)).limit(50);
 return <main><h1>Following</h1><div className="stream"><div>
 {me?<section className="box"><h2>Share an update</h2><p>Updates appear on <a href={"/p/"+me.slug}>your public profile</a> and in followers’ feeds.</p><Action action="post"/></section>:<p><a href="/manage">Publish a profile</a> to post updates.</p>}
 {updates.map(({name,slug,post})=><section className="box" key={post.id}><a href={"/p/"+slug}><strong>{name}</strong></a><small>{new Date(post.created).toUTCString()}</small><p className="bio">{post.body}</p>{slug===me?.slug&&<Action action="remove" id={post.id}/>}</section>)}
 {!updates.length&&<p>When you follow someone, their latest updates will appear here.</p>}</div>
 <aside><h2>People you follow</h2>{!friends.length&&<p>Open a friend’s profile link and select Follow.</p>}{friends.map(f=><div className="row" key={f.slug}><a href={"/p/"+f.slug}>{f.name}</a><Action action="unfollow" id={f.slug}/></div>)}</aside></div></main>
}
