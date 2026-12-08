import { createBrowserRouter, RouterProvider } from "react-router";
import { RepositoryPage } from "@/pages/repository";
import { SettingsPage } from "@/pages/settings";

const router = createBrowserRouter([
  {
    path: "/",
    element: <RepositoryPage />,
  },
  {
    path: "/settings",
    element: <SettingsPage />,
  },
]);

export function AppRouter() {
  return <RouterProvider router={router} />;
}
