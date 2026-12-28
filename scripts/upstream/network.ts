export type FetchJson = (url: string, body?: unknown) => Promise<unknown>;

export type FetchBytes = (url: string, length: number) => Promise<Uint8Array>;

export const USER_AGENT = "Earshot upstream check (github.com/tapresle/Earshot-Notes)";

export const fetchJson: FetchJson = async (url, body) => {
  const response = await fetch(url, {
    method: body === undefined ? "GET" : "POST",
    headers: { "User-Agent": USER_AGENT, "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (!response.ok) throw new Error(`${url} returned ${response.status}`);
  return response.json();
};

export const fetchBytes: FetchBytes = async (url, length) => {
  const response = await fetch(url, { headers: { "User-Agent": USER_AGENT, Range: `bytes=0-${length - 1}` } });
  if (response.status !== 206) {
    await response.body?.cancel();
    throw new Error(`${url} returned ${response.status} to a range request`);
  }
  return new Uint8Array(await response.arrayBuffer());
};
