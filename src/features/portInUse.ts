/** The backend's wording for a taken port (`mock/server.rs`, `webhook/server.rs`). */
const PORT_IN_USE = /^Port (\d+) is already in use/;

export const portInUse = (message: string): number | null => {
  const found = PORT_IN_USE.exec(message);
  return found ? Number(found[1]) : null;
};
