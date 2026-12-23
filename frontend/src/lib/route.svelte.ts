export type Route =
  | { page: "home" }
  | { page: "categories" }
  | { page: "account"; id: string };

function read(): Route {
  const [page, id] = location.hash.replace(/^#\/?/, "").split("/");
  if (page === "categories") return { page };
  if (page === "accounts" && id) return { page: "account", id };
  return { page: "home" };
}

export const route = $state({ current: read() as Route });

window.addEventListener("hashchange", () => {
  route.current = read();
  window.scrollTo(0, 0);
});
