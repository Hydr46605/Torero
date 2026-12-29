interface Recipe {
  id: string;
  title: string;
  lesson: string;
  detail: string;
  code: string;
  guide: string;
  action: string;
  result: string;
  context: string;
  initial: string;
}

export const recipes: Recipe[] = [
  {
    id: 'ping', title: 'Command', action: '/ping', context: 'Private reply',
    lesson: 'Answer a slash command',
    detail: 'The router binds a name to an async handler. Returning a private reply sends the answer only to the person who invoked the command. No message history is needed.',
    code: `router.chat("ping", "Check the connection", |_| async {
    Ok(Reply::private_message("Pong!"))
})?;`,
    guide: 'add-one-command', initial: 'Waiting for /ping',
    result: 'Run /ping in the test server. Only you should see “Pong!”.',
  },
  {
    id: 'hello', title: 'Options', action: '/hello', context: 'Private reply',
    lesson: 'Read a typed argument',
    detail: 'Declare the optional name before registering the command. The handler reads it as text and falls back to “there” if the field is absent or blank. Try both cases.',
    code: `let hello = Command::chat("hello", "Say hello")
    .with_option(CommandOption::text("name")
        .about("Who should I greet?"));
router.command(hello, |ctx| async move {
    let name = ctx.text_option("name")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("there");
    Ok(Reply::private_message(format!("Hello, {name}!")))
})?;`,
    guide: 'add-one-command', initial: 'Who should I greet?',
    result: 'Try /hello with the name Ada, then leave the field empty. Expect “Hello, Ada!” and “Hello, there!”.',
  },
  {
    id: 'vote', title: 'Buttons', action: '/vote', context: 'Message update',
    lesson: 'Route two buttons to one handler',
    detail: 'Both IDs share the vote prefix. The router passes the suffix to the handler. Calling update() changes the original private reply instead of posting a second message. This example stores no votes.',
    code: `router.chat("vote", "Choose a route", |_| async {
    let button = |id, label: &str| {
        Button::main_action(ComponentId::parse(id)?, label)
    };
    Ok(Reply::private_message("Which route?")
        .with_button(button("vote:coast", "Coast")?)
        .with_button(button("vote:hills", "Hills")?))
})?;
router.button("vote", |ctx| async move {
    let answer = match ctx.component_argument() {
        Some("coast") => "Coast it is.",
        Some("hills") => "Hills it is.",
        _ => "Unknown route.",
    };
    Ok(Reply::private_message(answer).update())
})?;`,
    guide: 'interactive-replies', initial: 'Waiting for /vote',
    result: 'Send /vote and pick Coast or Hills. Your private message should change in place. Run /vote again to choose another route.',
  },
  {
    id: 'poll', title: 'Poll', action: 'Send poll', context: 'Channel message',
    lesson: 'Publish a native Matador poll',
    detail: 'This is a one-shot HTTP request, not a slash command. The last argument is the duration in hours. Matador collects votes. Publishing does not cast a vote for the bot.',
    code: `let poll = Poll::new(
    "When should we meet?",
    &["Morning", "Afternoon"],
    24,
)?;
let message = MessagePayload::default().with_poll(poll);
client.send_message(&channel, &message).await?;`,
    guide: 'post-a-poll', initial: '24-hour poll',
    result: 'Check the channel for one poll with two options. If the request times out, check for an existing poll before sending again.',
  },
  {
    id: 'visible', title: 'Cache', action: '/visible', context: 'Private reply',
    lesson: 'Distinguish zero from unknown',
    detail: 'Each call reads the latest snapshot for this server. An empty list means zero visible members. A missing list means the count is unknown. Neither result proves membership or grants permission.',
    code: `let cache = ServerCache::default();
let reader = cache.clone();
router.chat("visible", "Count visible members", move |ctx| {
    let cache = reader.clone();
    async move {
        let count = ctx.ids().server_id.as_ref()
            .and_then(|id| cache.server(id))
            .and_then(|s| s.members().map(|m| m.len()));
        let text = match count {
            Some(n) => format!("Visible members: {n}"),
            None => "Member count unavailable.".into(),
        };
        Ok(Reply::private_message(text))
    }
})?;`,
    guide: 'track-visible-members', initial: 'Choose a snapshot',
    result: 'Run /visible in the server. Expect the visible member count, or “Member count unavailable.” if the gateway omitted the list.',
  },
];

function indent(code: string, spaces: number) {
  return code.replace(/^/gm, ' '.repeat(spaces));
}

// The playground and the files offered for download share the same handlers.
export function program({ id, code }: Recipe) {
  const poll = id === 'poll';
  const setup = poll ? '' : `    let mut router = Router::new();
${indent(code, 4)}
`;
  const bot = poll ? 'Bot::new(client.clone(), Router::new())'
    : `Bot::from_env(router)?${id === 'visible' ? '.with_server_cache(cache)' : ''}`;
  const deploy = poll ? `        [mode, id] if mode == "post" => {
            let channel = MatadorId::parse(id)?;
${indent(code, 12)}
            println!("Poll sent.");
        }` : `        [mode, id] if mode == "add-server" => {
            let scope = Scope::Server(ServerId::parse(id)?);
            bot.create_command(CommandKind::Chat, "${id}", scope).await?;
            println!("Registered /${id}.");
        }
        [mode] if mode == "listen" => bot.run().await?,`;
  return `use torero::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
${setup}    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.is_empty() {
        println!("${poll ? 'Poll' : '/' + id} ready. No requests sent.");
        return Ok(());
    }

${poll ? '    let client = Client::new(BotToken::from_env()?)?;\n' : ''}    let bot = ${bot};
    match args.as_slice() {
        [mode] if mode == "probe" => {
            bot.probe().await?;
            println!("Gateway sent READY.");
        }
${deploy}
        _ => return Err(Error::InvalidInput("expected: probe | ${poll ? 'post CHANNEL_ID' : 'add-server SERVER_ID | listen'}")),
    }
    Ok(())
}
`;
}
