import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __music_player as MusicPlayer } from "../../../src/components/__music_player";

describe("music player", () => {

  beforeEach(() => {

    vi.stubGlobal("URL", { createObjectURL: vi.fn(() => "blob:track"), revokeObjectURL: vi.fn() });
    vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => undefined);

  });

  afterEach(() => {

    cleanup();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();

  });

  it("loads local audio and exposes transport, seek, and volume controls", async () => {

    render(<MusicPlayer visible />);
    const file = new File(["audio"], "night-drive.mp3", { type: "audio/mpeg" });

    fireEvent.change(screen.getByLabelText("Choose local audio"), { target: { files: [file] } });

    expect(await screen.findByText("night-drive")).toBeInTheDocument();
    expect(URL.createObjectURL).toHaveBeenCalledWith(file);
    expect(screen.getByRole("button", { name: "Play track" })).toBeEnabled();
    expect(screen.getByRole("slider", { name: "Music position" })).toBeDisabled();
    expect(screen.getByRole("slider", { name: "Music volume" })).toHaveValue("0.72");

    fireEvent.change(screen.getByRole("slider", { name: "Music volume" }), { target: { value: "0.5" } });
    await waitFor(() => expect(screen.getByRole("slider", { name: "Music volume" })).toHaveValue("0.5"));

  });

  it("stops showing playback as active after the panel is hidden", async () => {

    const view = render(<MusicPlayer visible />);
    const file = new File(["audio"], "night-drive.mp3", { type: "audio/mpeg" });

    fireEvent.change(screen.getByLabelText("Choose local audio"), { target: { files: [file] } });
    const audio = view.container.querySelector("audio");
    expect(audio).not.toBeNull();
    fireEvent.play(audio!);
    expect(await screen.findByRole("button", { name: "Pause track" })).toBeEnabled();

    view.rerender(<MusicPlayer visible={false} />);
    view.rerender(<MusicPlayer visible />);

    expect(await screen.findByRole("button", { name: "Play track" })).toBeEnabled();

  });

});
