import { sqliteTable, text } from "drizzle-orm/sqlite-core";
export const profiles = sqliteTable("profiles", {
  owner: text("owner").primaryKey(),
  slug: text("slug").notNull().unique(),
  content: text("content").notNull(),
  updated: text("updated").notNull(),
});
import { primaryKey, integer } from "drizzle-orm/sqlite-core";
export const follows=sqliteTable("follows",{
 viewer:text("viewer").notNull(),
 target:text("target").notNull().references(()=>profiles.slug,{onDelete:"cascade"})
},t=>[primaryKey({columns:[t.viewer,t.target]})]);
export const posts=sqliteTable("posts",{
 id:text("id").primaryKey(),
 author:text("author").notNull().references(()=>profiles.slug,{onDelete:"cascade"}),
 body:text("body").notNull(),
 created:integer("created").notNull()
});
