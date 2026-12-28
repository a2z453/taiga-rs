CREATE TABLE `follows` (
	`viewer` text NOT NULL,
	`target` text NOT NULL,
	PRIMARY KEY(`viewer`, `target`),
	FOREIGN KEY (`target`) REFERENCES `profiles`(`slug`) ON UPDATE no action ON DELETE cascade
);
--> statement-breakpoint
CREATE TABLE `posts` (
	`id` text PRIMARY KEY NOT NULL,
	`author` text NOT NULL,
	`body` text NOT NULL,
	`created` integer NOT NULL,
	FOREIGN KEY (`author`) REFERENCES `profiles`(`slug`) ON UPDATE no action ON DELETE cascade
);
