// The twin of `MacPipe` and of `Delay` at `T = Option<u8>` and `N = 3` (section E.3 of the specification): a multiply-accumulate pipeline and a delay line,
// one clock for both. 560 valid products of 2^30 pass the 40 levels of the accumulator, so its wrap shows.
// Kept from showing: every register has an initial value; an `Option` has no Verilog type, so the line carries a tag beside the byte and what is compared is
// `shown`, the byte or 255 when there is none; the operands change at the falling edge, never with the edge that reads them.
`timescale 1ns/1ns
module pipeline(input wire clk, input wire signed [15:0] a, input wire signed [15:0] b, input wire valid_in,
                output reg signed [39:0] acc, output reg valid_out);
    reg signed [15:0] a1 = 16'sd0;
    reg signed [15:0] b1 = 16'sd0;
    reg v1 = 1'b0;
    reg signed [31:0] p2 = 32'sd0;
    reg v2 = 1'b0;
    initial begin
        acc = 40'sd0;
        valid_out = 1'b0;
    end
    always @(posedge clk) begin
        a1 <= a;
        b1 <= b;
        v1 <= valid_in;
        p2 <= 32'(a1) * 32'(b1);
        v2 <= v1;
        if (v2) acc <= acc + 40'(p2);
        valid_out <= v2;
    end
endmodule

module delay(input wire clk, input wire [8:0] d, output wire [8:0] q);
    reg [8:0] r0 = 9'd0;
    reg [8:0] r1 = 9'd0;
    reg [8:0] r2 = 9'd0;
    assign q = r2;
    always @(posedge clk) begin
        r0 <= d;
        r1 <= r0;
        r2 <= r1;
    end
endmodule

module testbench;
    reg clk = 1'b0;
    reg signed [15:0] a = 16'sd3;
    reg signed [15:0] b = 16'sd4;
    reg valid = 1'b1;
    reg some = 1'b1;
    reg [7:0] x = 8'd1;
    reg [9:0] edges = 10'd0;
    wire signed [39:0] acc;
    wire valid_out;
    wire [8:0] q;
    wire [7:0] shown = q[8] ? q[7:0] : 8'd255;
    pipeline dut(.clk(clk), .a(a), .b(b), .valid_in(valid), .acc(acc), .valid_out(valid_out));
    delay line(.clk(clk), .d({some, x}), .q(q));

    always #5 clk = !clk;

    always @(negedge clk) begin
        edges <= edges + 10'd1;
        case (edges)
            10'd0: begin a <= -16'sd2; b <= 16'sd5; x <= 8'd2; end
            10'd1: begin valid <= 1'b0; some <= 1'b0; end
            10'd2: begin a <= 16'sd32767; b <= -16'sd32768; valid <= 1'b1; some <= 1'b1; x <= 8'd3; end
            10'd3: begin a <= -16'sd32768; b <= -16'sd32768; x <= 8'd4; end
            10'd563: valid <= 1'b0;
            default: ;
        endcase
    end

    always_comb $display("a %0d %b", $time, a);
    always_comb $display("b %0d %b", $time, b);
    always_comb $display("valid %0d %b", $time, valid);
    always_comb $display("acc %0d %b", $time, acc);
    always_comb $display("valid_out %0d %b", $time, valid_out);
    always_comb $display("shown %0d %b", $time, shown);

    initial #5702 $finish;
endmodule
