import {getDb} from "@/db";
import {profiles,follows,posts} from "@/db/schema";
import {eq,and,desc,count} from "drizzle-orm";
import {notFound} from "next/navigation";
import Card from "../../Card";
import Action from "../../Action";
import {getChatGPTUser,chatGPTSignInPath} from "../../chatgpt-auth";
import {readProfile} from "../../model";
export const dynamic="force-dynamic";
export const metadata={robots:{index:false,follow:false}};
export default async function View({params}:{params:Promise<{slug:string}>}){
 const {slug}=await params;
 const db=getDb();
 const [row]=await db.select().from(profiles).where(eq(profiles.slug,slug)).limit(1);
 if(!row)notFound();
 const user=await getChatGPTUser();
 const me=user?.userId===row.owner;
 const following=user&&!me?(await db.select().from(follows).where(and(eq(follows.viewer,user.userId),eq(follows.target,slug)))).length>0:false;
 const [total]=await db.select({n:count()}).from(follows).where(eq(follows.target,slug));
 const updates=await db.select().from(posts).where(eq(posts.author,slug)).orderBy(desc(posts.created)).limit(me?500:25);
 return <main><Card p={readProfile(JSON.parse(row.content))}/><div className="row"><p>{total.n} {total.n===1?"follower":"followers"} · Profile updated {row.updated.slice(0,10)}</p>
 {me?<a href="/feed">Share an update</a>:user?<Action action={following?"unfollow":"follow"} id={slug}/>:<a className="btn" target="_top" href={chatGPTSignInPath("/p/"+slug)}>Sign in to follow</a>}</div>
 {updates.length>0&&<h2>Updates</h2>}{updates.map(post=><section className="box" key={post.id}><small>{new Date(post.created).toUTCString()}</small><p className="bio">{post.body}</p>{me&&<Action action="remove" id={post.id}/>}</section>)}</main>
}
