//! A private status card. Starting the example never replaces commands.

use torero::prelude::*;

fn routes() -> Result<Router> {
    let mut router = Router::new();
    router.command(Command::chat("status", "Check the bot"), |_| async {
        let button = Button::colored_action(
            ComponentId::parse("status:refresh")?,
            "Refresh",
            ButtonColor::Green,
        )?;
        Ok(Reply::private_message("Online").with_button(button))
    })?;
    router.button("status:refresh", |_| async {
        Ok(Reply::private_message("Still online").update())
    })?;
    Ok(router)
}

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let router = routes()?;
    let args: Vec<_> = std::env::args().skip(1).collect();
    let connect = || Bot::from_env(router.clone());
    match args.as_slice() {
        [] => println!("{}", serde_json::to_string_pretty(router.commands())?),
        [mode] if mode == "probe" => {
            connect()?.probe().await?;
            println!("Bot identity verified. The gateway sent READY.");
        }
        [mode, id] if mode == "add-server" => {
            let scope = Scope::Server(ServerId::parse(id)?);
            connect()?
                .create_command(CommandKind::Chat, "status", scope)
                .await?;
            println!("Added /status. Run the example with listen to answer it.");
        }
        [mode, id] if mode == "replace-server" => {
            connect()?
                .replace_commands(Scope::Server(ServerId::parse(id)?))
                .await?;
        }
        [mode] if mode == "listen" => {
            connect()?
                .run_until(async {
                    if let Err(error) = tokio::signal::ctrl_c().await {
                        eprintln!("Cannot listen for Ctrl+C: {error}");
                    }
                })
                .await?;
        }
        _ => {
            return Err(
                "usage: bot [probe | add-server SERVER_ID | replace-server SERVER_ID | listen]"
                    .into(),
            );
        }
    }
    Ok(())
}
