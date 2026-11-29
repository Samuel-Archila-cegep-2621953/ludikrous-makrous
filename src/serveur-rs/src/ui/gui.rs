use eframe::egui;
use eframe::wgpu::wgc::command::PassErrorScope;
use tokio::sync::broadcast;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
use tokio::sync::oneshot::Receiver;
use std::time::{Instant, Duration};
use std::collections::VecDeque;
use crate::utils::*;
use crate::abstract_player::*;

pub enum ToUiMessage {
    ConnectedPlayers((Id, String))
}

pub enum FromUiMessage {
    
}


struct ServerGui {
    system: System,
    last_poll: Instant,
    tick: f64,
    cpu_history: VecDeque<(Percentage, f64)>,
    ram_history: VecDeque<(Percentage, f64)>,
    ram_total: GiB,
    players: Vec<(Id, String)>,
    channel: (broadcast::Sender<FromUiMessage>, broadcast::Receiver<ToUiMessage>),
    server_name: String,
    server_desc: String
}

//impl std::default::Default for ServerGui {
impl ServerGui {
    const MAX_SAMPLES: usize = 64;
    const POLLING_INTERVAL: Duration = Duration::from_millis(500);
    const REPAINT_INTERVAL: Duration = Duration::from_millis(17); // Approx 60hz
    
    fn init(server_name: &str, server_desc: &str, tx: broadcast::Sender<FromUiMessage>, rx: broadcast::Receiver<ToUiMessage>) -> Self {
        /*
        let mut sys = System::new_all().expect("Failed to initialize System");
        sys.refresh_cpu_usage();
        sys.refresh_cpu_frequency();
        sys.refresh_memory();
         */
        
        let mut sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(
                    CpuRefreshKind::nothing()
                        .with_frequency()
                        .with_usage()
                )
                .with_memory(
                    MemoryRefreshKind::nothing()
                        .with_ram()
        )).expect("Failed to initialize System");
        
        sys.refresh_cpu_usage();
        sys.refresh_cpu_frequency();
        sys.refresh_memory();
        
        let total_ram = sys.total_memory() as f64  / B_TO_GB;
        let used_ram = sys.used_memory() as f64 / B_TO_GB;
        let cpu_now = sys.global_cpu_usage();
        
        let mut ram_history = VecDeque::with_capacity(Self::MAX_SAMPLES);
        let mut cpu_history = VecDeque::with_capacity(Self::MAX_SAMPLES);
        
        ram_history.push_back((Percentage(used_ram), 0f64));
        cpu_history.push_back((Percentage(used_ram), 0f64));
        
        Self {
            system: sys,
            last_poll: Instant::now(),
            tick: 0.0,
            players: Vec::new(),
            channel: (tx, rx),
            server_name: server_name.to_string(),
            server_desc: server_desc.to_string(),
            cpu_history,
            ram_history,
            ram_total: GiB(total_ram)
            
        }
    }
    
    fn try_sample(&mut self) {
        if !(self.last_poll.elapsed() >= Self::POLLING_INTERVAL) {
            return;
        }
        
        self.system.refresh_cpu_frequency();
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.last_poll = Instant::now();
        
        let ram_used = self.ram_usage_as_percent();
        let cpu_used = self.cpu_usage_as_percent()
        //let cpu_used = 
        
        if self.cpu_history.len() >= Self::MAX_SAMPLES {
            self.cpu_history.pop_front();
        }
        
        if self.ram_history.len() >= Self::MAX_SAMPLES {
            self.cpu_history.pop_front();
        }
        
        self.tick += Self::POLLING_INTERVAL.as_secs_f64();
        
        self.cpu_history.push_back((cpu_used, self.tick));
        self.ram_history.push_back((ram_used, self.tick));
    }
    
    #[inline]
    fn ram_usage_as_percent(&mut self) -> Percentage {
        let used = self.system.used_memory() as f64 / B_TO_GB;
        let percent = if self.ram_total > 0.0 {
            Percentage(used / self.ram_total)
        } else {
            Percentage(0.0)
        };
        percent
    }
    
    fn cpu_usage_as_percent(&mut self) -> Percentage {
        Percentage(self.system.global_cpu_usage() as f64 / B_TO_GB)
    }
}

pub fn gui(tx: broadcast::Sender<u8>) {
    
}

impl eframe::App for ServerGui {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        
        ui.request_repaint_after(Self::REPAINT_INTERVAL);
        
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(self.server_name.as_str());
            
            ui.separator();
            
        });
    }
}