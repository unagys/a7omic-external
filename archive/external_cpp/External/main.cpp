#include <filesystem>
#include <cstdint>
#include <iostream>
#include <windows.h>
#include <thread>
#include <chrono>
#include <atomic>
#include "src/memory/memory.h"
#include "src/sdk/offsets.h"
#include "src/sdk/sdk.h"
#include "src/core/cache/cache.h"
#include "src/core/globals/globals.h"
#include "src/core/tp_handler/tp_handler.h"
#include "src/core/features/visuals/visuals.h"
#include "src/core/features/aimbot/aimbot.h"
#include "src/core/features/exploits/exploits.h"
#include "src/render/render.h"

namespace
{
	constexpr const char* app = "RobloxPlayerBeta.exe";
	constexpr const wchar_t* apptitle = L"Roblox";

	void wait_for_close()
	{
		std::cout << "\n[*] press Enter to close...";
		std::cout.flush();
		std::cin.get();
	}

	bool init_error(const char* message)
	{
		std::cerr << "[!] " << message << "\n";
		return false;
	}

	template <typename T>
	bool checked_pointer_read(std::uint64_t address, T& value, const char* label)
	{
		std::intptr_t status = 0;
		SIZE_T bytes_read = 0;
		if (!memory->read_checked(address, value, status, bytes_read)) {
			std::cerr << "[!] " << label << " read failed at 0x" << std::hex << address
				<< " (NTSTATUS 0x" << static_cast<std::uint32_t>(status)
				<< ", bytes " << std::dec << bytes_read << ")\n";
			return false;
		}

		std::cout << "[+] " << label << " @ 0x" << std::hex << address
			<< " -> 0x" << static_cast<std::uint64_t>(value) << std::dec << "\n";
		return true;
	}

	bool resolve_visual_engine(std::uint64_t base_address, std::uint64_t data_model, uintptr_t& visual_engine)
	{
		auto global_address = base_address + Offsets::VisualEngine::Pointer;
		if (!checked_pointer_read(global_address, visual_engine, "VisualEngine(global)")) {
			return false;
		}
		if (visual_engine != 0) {
			return true;
		}

		std::cout << "[*] global VisualEngine is null; trying DataModel -> RenderView chain\n";

		uintptr_t render_view_step1 = 0;
		if (!checked_pointer_read(
			data_model + Offsets::DataModel::ToRenderView1,
			render_view_step1,
			"RenderView(step 1)")) {
			return false;
		}

		uintptr_t render_view_step2 = 0;
		if (!render_view_step1 || !checked_pointer_read(
			render_view_step1 + Offsets::DataModel::ToRenderView2,
			render_view_step2,
			"RenderView(step 2)")) {
			return false;
		}

		uintptr_t render_view = 0;
		if (!render_view_step2 || !checked_pointer_read(
			render_view_step2 + Offsets::DataModel::ToRenderView3,
			render_view,
			"RenderView(step 3)")) {
			return false;
		}

		if (!render_view || !checked_pointer_read(
			render_view + Offsets::RenderView::VisualEngine,
			visual_engine,
			"VisualEngine(RenderView)")) {
			return false;
		}

		return visual_engine != 0;
	}

	bool isgamerunning(const wchar_t* windowTitle)
	{
		return FindWindowW(nullptr, windowTitle) != nullptr;
	}

	void thread()
	{
		while (Globals::running) {
			auto character = Globals::localPlayer.GetModelRef();
			if (character.Addr == 0) {
				std::this_thread::sleep_for(std::chrono::milliseconds(50));
				continue;
			}

			auto humanoid = character.FindChildByClass("Humanoid");
			if (humanoid.Addr == 0) {
				std::this_thread::sleep_for(std::chrono::milliseconds(50));
				continue;
			}

			if (variables::Local::speedEnabled) {
				RBX::ModifyWalkSpeed(humanoid, variables::Local::walkSpeed);
			}

			if (variables::Local::jumpEnabled) {
				RBX::ModifyJumpPower(humanoid, variables::Local::jumpPower);
			}

			static bool lastDesyncState = false;
			if (variables::Local::desyncEnabled != lastDesyncState) {
				auto baseAddr = memory->get_module_address();
				if (baseAddr) {
					auto desyncAddr = baseAddr + Desync::PhysicsSenderMaxBandwidthBps;
					if (variables::Local::desyncEnabled) {
						memory->write<float>(desyncAddr, 0.0f);
					}
					else {
						memory->write<float>(desyncAddr, 5.431432847722991e-41f);
					}
					lastDesyncState = variables::Local::desyncEnabled;
				}
			}

			std::this_thread::sleep_for(std::chrono::milliseconds(50));
		}
	}

	bool init()
	{
		std::cout << "[*] expected client version: " << Offsets::ClientVersion << "\n";

		if (!memory->find_process_id(app)) {
			if (memory->get_process_match_count() > 1) {
				return init_error("multiple matching processes found; close the non-target instance before retrying");
			}
			return init_error("target process was not found");
		}

		std::cout << "[+] target pid: " << memory->get_process_id() << "\n";

		if (!memory->attach_to_process(app)) {
			std::cerr << "[!] OpenProcess failed (Windows error " << GetLastError() << ")\n";
			return false;
		}

		if (!memory->find_module_address(app)) {
			return init_error("unable to find the target module address");
		}

		auto baseAddr = memory->get_module_address();
		if (!baseAddr) {
			return init_error("base address is null");
		}
		std::cout << "[+] module base: 0x" << std::hex << baseAddr << std::dec << "\n";

		auto fakeDataModelAddr = baseAddr + Offsets::FakeDataModel::Pointer;
		uintptr_t fakeDataModel = 0;
		if (!checked_pointer_read(fakeDataModelAddr, fakeDataModel, "FakeDataModel")) {
			return false;
		}
		if (!fakeDataModel) {
			return init_error("FakeDataModel pointer is null; verify the offsets for this exact client build");
		}

		auto dataModelAddr = fakeDataModel + Offsets::FakeDataModel::RealDataModel;
		uintptr_t dataModelPtr = 0;
		if (!checked_pointer_read(dataModelAddr, dataModelPtr, "DataModel")) {
			return false;
		}
		if (!dataModelPtr) {
			return init_error("DataModel pointer is null; verify the offsets for this exact client build");
		}

		uintptr_t visualEngine = 0;
		if (!resolve_visual_engine(baseAddr, dataModelPtr, visualEngine)) {
			return init_error("unable to resolve VisualEngine from either the global pointer or RenderView chain");
		}

		Globals::dataModel = RBX::RbxInstance(dataModelPtr);
		Globals::renderEngine = RBX::RenderEngine(visualEngine);
		Globals::workspace = Globals::dataModel.FindChildByClass("Workspace");
		Globals::players = Globals::dataModel.FindChildByClass("Players");
		Globals::camera = Globals::workspace.FindChildByClass("Camera");

		auto localPlayerAddr = memory->read<uintptr_t>(Globals::players.Addr + Offsets::Player::LocalPlayer);
		Globals::localPlayer = RBX::RbxInstance(localPlayerAddr);

		system("cls");
		// for debugging.
		//std::cout << "[+] DataModel: 0x" << std::hex << dataModelPtr << std::dec << "\n";
		//std::cout << "[+] VisualEngine: 0x" << std::hex << visualEngine << std::dec << "\n";
		//std::cout << "[+] Workspace: 0x" << std::hex << Globals::workspace.Addr << std::dec << "\n";
		//std::cout << "[+] Players: 0x" << std::hex << Globals::players.Addr << std::dec << "\n";
		//std::cout << "[+] Camera: 0x" << std::hex << Globals::camera.Addr << std::dec << "\n";
		//std::cout << "[+] LocalPlayer: 0x" << std::hex << localPlayerAddr << std::dec << "\n\n";

		return true;
	}
}


std::int32_t main()
{
	SetConsoleTitleA("sexy");

	if (!init()) {
		wait_for_close();
		return 1;
	}

	OverlayWindow overlay;
	if (!overlay.Initialize()) {
		std::cout << "[!] failed to initialize overlay\n";
		wait_for_close();
		return -1;
	}

	std::cout << "[+] overlay initialized\n";
	std::cout << "[*] press insert to toggle menu\n\n";

	std::thread tpThread(Core::tp_handler::thread);
	std::thread localThread(thread);
	std::thread animThread(animation_changer);
	int frameCounter = 0;

	while (memory->IsConnected() && Globals::running) {
		if (!isgamerunning(apptitle)) {
			break;
		}

		if (GetAsyncKeyState(VK_INSERT) & 1) { // 0x2D
			variables::menuOpen = !variables::menuOpen;
			std::cout << "[*] menu " << (variables::menuOpen ? "opened" : "closed") << "\n";
		}

		overlay.BeginFrame();
		overlay.RenderMenu();

		ImDrawList* drawList = ImGui::GetBackgroundDrawList();
		overlay.render(drawList);

		const bool gameStateReady =
			Globals::renderEngine.Addr != 0 &&
			Globals::players.Addr != 0 &&
			Globals::localPlayer.Addr != 0;

		if (gameStateReady) {
			if (frameCounter % 3 == 0) {
				PlayerCache::updateplayers();
			}
			frameCounter++;

			auto viewMatrix = Globals::renderEngine.GetViewMat();
			Aimbot::RunAimbot(viewMatrix);
			Visuals::RenderESP(drawList, viewMatrix);
		}

		overlay.EndFrame();

		if (!gameStateReady) {
			std::this_thread::sleep_for(std::chrono::milliseconds(10));
		}
	}

	Globals::running = false;
	if (tpThread.joinable()) {
		tpThread.join();
	}
	if (localThread.joinable()) {
		localThread.join();
	}
	if (animThread.joinable()) {
		animThread.detach();
	}

	overlay.Cleanup();
	return 0;
}
