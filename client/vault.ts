import { readFileSync } from "node:fs";
import { homedir } from "node:os";
import { parseArgs } from "node:util";
import anchor, { type Idl } from "@anchor-lang/core";
import { Connection, Keypair, LAMPORTS_PER_SOL, PublicKey } from "@solana/web3.js";

const { AnchorProvider, BN, Program, Wallet } = anchor;
type BN = InstanceType<typeof BN>;

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    url: { type: "string", default: process.env.ANCHOR_PROVIDER_URL ?? "https://api.devnet.solana.com" },
    keypair: { type: "string", default: process.env.ANCHOR_WALLET ?? `${homedir()}/.config/solana/id.json` },
  },
});
const [command, solArg] = positionals;

const idl = JSON.parse(
  readFileSync(new URL("../target/idl/anchor_sol_vault.json", import.meta.url), "utf8"),
) as Idl;
const secret = Uint8Array.from(JSON.parse(readFileSync(values.keypair, "utf8")));
const wallet = new Wallet(Keypair.fromSecretKey(secret));
const connection = new Connection(values.url, "confirmed");
const program = new Program(idl, new AnchorProvider(connection, wallet, { commitment: "confirmed" }));

const owner = wallet.publicKey;
const [state] = PublicKey.findProgramAddressSync([Buffer.from("state"), owner.toBuffer()], program.programId);
const [vault] = PublicKey.findProgramAddressSync([Buffer.from("vault"), state.toBuffer()], program.programId);
const accounts = { owner, state, vault };

function lamports(sol: string | undefined): BN {
  if (!sol || !/^\d+(\.\d{1,9})?$/.test(sol)) throw new Error("give an amount in SOL, e.g. 0.4");
  const [whole, frac = ""] = sol.split(".");
  return new BN(whole).mul(new BN(LAMPORTS_PER_SOL)).add(new BN(frac.padEnd(9, "0")));
}

function explorer(kind: "tx" | "address", id: string): string {
  const cluster = values.url.includes("devnet")
    ? "devnet"
    : `custom&customUrl=${encodeURIComponent(values.url)}`;
  return `https://explorer.solana.com/${kind}/${id}?cluster=${cluster}`;
}

async function show() {
  console.log(`owner ${owner.toBase58()}  ${(await connection.getBalance(owner)) / LAMPORTS_PER_SOL} SOL`);
  console.log(`state ${state.toBase58()}  ${(await connection.getAccountInfo(state)) ? "exists" : "missing"}`);
  console.log(`vault ${vault.toBase58()}  ${(await connection.getBalance(vault)) / LAMPORTS_PER_SOL} SOL`);
  console.log(explorer("address", vault.toBase58()));
}

async function run(): Promise<string | undefined> {
  switch (command) {
    case "init":
      return program.methods.initialize().accounts(accounts).rpc();
    case "deposit":
      return program.methods.deposit(lamports(solArg)).accounts(accounts).rpc();
    case "withdraw":
      return program.methods.withdraw(lamports(solArg)).accounts(accounts).rpc();
    case "close":
      return program.methods.close().accounts(accounts).rpc();
    case "show":
      await show();
      return undefined;
    default:
      throw new Error("usage: pnpm vault init|deposit <sol>|withdraw <sol>|close|show [--url URL] [--keypair PATH]");
  }
}

const sig = await run();
if (sig) {
  console.log(explorer("tx", sig));
  await show();
}
